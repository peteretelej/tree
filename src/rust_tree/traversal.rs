use std::fs;
use std::fs::OpenOptions;
use std::io;
use std::io::{BufWriter, Write};
use std::path::Path;
use std::time::{SystemTime, UNIX_EPOCH};

// Add import for Unix permissions
#[cfg(unix)]
use std::os::unix::fs::PermissionsExt;

use crate::rust_tree::display::{colorize_path, colorize_virtual_path};
use crate::rust_tree::icons::IconManager;
// Conditionally import the permissions formatter only on Unix
#[cfg(unix)]
use crate::rust_tree::display::format_permissions_unix;
use crate::rust_tree::fromfile::{
    build_virtual_tree, parse_file_listing, read_file_listing, FileEntry, VirtualTree,
};
use crate::rust_tree::gitignore::{glob_text, GitignoreRules};
use crate::rust_tree::options::TreeOptions;
use crate::rust_tree::utils::bytes_to_human_readable;

#[derive(Clone, Copy)]
enum IndentState {
    Normal,
    Highlight,
    IsParentLast,
}

fn format_date(time: SystemTime) -> String {
    let seconds = match time.duration_since(UNIX_EPOCH) {
        Ok(d) => i128::from(d.as_secs()),
        Err(e) => {
            -i128::from(e.duration().as_secs()) - i128::from(e.duration().subsec_nanos() != 0)
        }
    };
    let days = seconds.div_euclid(86400);
    let clock = seconds.rem_euclid(86400);
    // Each Gregorian 400-year cycle has exactly 146097 days.
    let mut year = 1970 + days.div_euclid(146097) * 400;
    let mut day = days.rem_euclid(146097);
    let leap = |y: i128| y % 4 == 0 && (y % 100 != 0 || y % 400 == 0);
    loop {
        let length = if leap(year) { 366 } else { 365 };
        if day < length {
            break;
        }
        day -= length;
        year += 1;
    }
    let feb = if leap(year) { 29 } else { 28 };
    let mut month = 1;
    for length in [31, feb, 31, 30, 31, 30, 31, 31, 30, 31, 30, 31] {
        if day < length {
            break;
        }
        day -= length;
        month += 1;
    }
    format!(
        "{year:04}-{month:02}-{:02} {:02}:{:02}:{:02}",
        day + 1,
        clock / 3600,
        clock / 60 % 60,
        clock % 60
    )
}

#[test]
fn dates_span_epoch_and_centuries() {
    use std::time::Duration;
    assert_eq!(
        format_date(UNIX_EPOCH - Duration::from_millis(1)),
        "1969-12-31 23:59:59"
    );
    for (seconds, date) in [
        (951782400, "2000-02-29"),
        (3155760000, "2070-01-01"),
        (4107542400, "2100-03-01"),
    ] {
        assert_eq!(
            format_date(UNIX_EPOCH + Duration::from_secs(seconds)),
            format!("{date} 00:00:00")
        );
    }
}

struct EntryInfo {
    path: std::path::PathBuf,
    metadata: fs::Metadata,
    targets_dir: bool,
    children: Vec<EntryInfo>,
}

fn read_entry(
    entry: &fs::DirEntry,
    options: &TreeOptions,
    parent_matched: bool,
    rules: &GitignoreRules,
    root: &Path,
    lookup_type: impl FnOnce(&fs::DirEntry) -> io::Result<fs::FileType>,
) -> io::Result<Option<EntryInfo>> {
    let name = entry.file_name();
    if !options.all_files && name.as_encoded_bytes().starts_with(b".") {
        return Ok(None);
    }
    let name = glob_text(&name);
    if options.exclude_patterns.iter().any(|p| p.matches(&name)) {
        return Ok(None);
    }
    let path = entry.path();
    let file_type = match lookup_type(entry) {
        Ok(file_type) => file_type,
        Err(error) if options.dir_only || !rules.is_empty() => {
            eprintln!("Warning: Could not get file type for {path:?}: {error}");
            return Ok(None);
        }
        Err(error) => return Err(error),
    };
    if !rules.is_empty()
        && rules.is_ignored(path.strip_prefix(root).unwrap_or(&path), file_type.is_dir())
    {
        return Ok(None);
    }
    if !file_type.is_dir()
        && !parent_matched
        && !options.pattern_glob.is_empty()
        && !options.pattern_glob.iter().any(|p| p.matches(&name))
    {
        return Ok(None);
    }
    let targets_dir = file_type.is_dir() || (file_type.is_symlink() && path.is_dir());
    if options.dir_only && !targets_dir {
        return Ok(None);
    }
    let metadata = entry.metadata()?;
    #[cfg(windows)]
    if !options.all_files {
        use std::os::windows::fs::MetadataExt;
        const FILE_ATTRIBUTE_HIDDEN: u32 = 0x2;
        if metadata.file_attributes() & FILE_ATTRIBUTE_HIDDEN != 0 {
            return Ok(None);
        }
    }
    Ok(Some(EntryInfo {
        path,
        metadata,
        targets_dir,
        children: Vec::new(),
    }))
}

fn format_entry_line(
    info: &EntryInfo,
    options: &TreeOptions,
    indent_state: &[IndentState],
    is_last: bool,
    this_entry_matches: bool,
    has_parent_matched: bool,
    icon_manager: Option<&IconManager>,
) -> std::io::Result<String> {
    let path = &info.path;
    let mut line = String::new();
    let metadata = &info.metadata;
    let file_type = metadata.file_type();

    // --- Permissions (optional, Unix only) ---
    if options.print_permissions {
        #[cfg(unix)]
        {
            let mode = metadata.permissions().mode();
            let perms_str = format_permissions_unix(mode, file_type.is_dir());
            line.push_str(&perms_str);
            line.push(' '); // Add space after permissions
        }
        #[cfg(not(unix))] // On non-unix, add placeholder space? Or just nothing?
        {
            // Currently adds nothing on non-Unix platforms
        }
    }

    // --- Indentation ---
    // Indent only if not disabled and depth > 0.
    // Note: indent_state is empty when depth == 0.
    if !options.no_indent && !indent_state.is_empty() {
        for indent_state in indent_state.iter() {
            match indent_state {
                IndentState::Normal => {
                    let vertical_line = if options.ascii { "|   " } else { "│   " };
                    line.push_str(vertical_line);
                }
                IndentState::Highlight => {
                    let vertical_line = if options.ascii { "|   " } else { "│   " };
                    line.push_str(&ansi_term::Colour::Red.paint(vertical_line).to_string());
                }
                IndentState::IsParentLast => line.push_str("    "),
            }
        }
    }

    // --- Line Prefix (├──, └──) ---
    // ASCII glyphs match display_virtual_entry so that `--fromfile -A` and a
    // filesystem walk of the same tree render identically.
    let line_prefix = match (options.no_indent, is_last, options.ascii) {
        (true, _, _) => "",
        (false, true, true) => "`-- ",
        (false, true, false) => "└── ",
        (false, false, true) => "|-- ",
        (false, false, false) => "├── ",
    };
    if has_parent_matched && !options.no_color {
        line.push_str(&ansi_term::Colour::Red.paint(line_prefix).to_string());
    } else {
        line.push_str(line_prefix);
    }

    // --- Name (potentially colored) ---
    let name_part = if options.full_path {
        path.display().to_string()
    } else {
        path.file_name()
            .unwrap_or_default()
            .to_string_lossy()
            .into_owned()
    };

    // Add icon if enabled
    let display_name = if let Some(icon_manager) = icon_manager {
        let icon = icon_manager.get_icon_for_entry(path, info.targets_dir);
        format!("{icon} {name_part}")
    } else {
        name_part
    };

    let colored_name = if this_entry_matches && !options.no_color {
        ansi_term::Colour::Red.paint(&display_name).to_string()
    } else if options.no_color || !options.color {
        display_name
    } else {
        colorize_path(path, file_type, &display_name)
    };
    line.push_str(&colored_name);

    // --- Append indicator if -F/--classify is enabled ---
    if options.classify {
        let indicator = if file_type.is_dir() {
            "/"
        } else if file_type.is_symlink() {
            "@"
        } else {
            #[cfg(unix)]
            {
                use std::os::unix::fs::FileTypeExt;
                if file_type.is_fifo() {
                    "|"
                } else if file_type.is_socket() {
                    "="
                } else if file_type.is_file() && metadata.permissions().mode() & 0o111 != 0 {
                    "*"
                } else {
                    ""
                }
            }
            #[cfg(not(unix))]
            {
                use is_executable::IsExecutable;
                if file_type.is_file() && path.is_executable() {
                    "*"
                } else {
                    ""
                }
            }
        };
        line.push_str(indicator);
    }

    // --- Size (optional) ---
    if !file_type.is_dir() && (options.print_size || options.human_readable) {
        let size = metadata.len();
        let size_str = if options.human_readable {
            format!(" [{}]", bytes_to_human_readable(size))
        } else {
            format!(" [{size:5}B]")
        };
        line.push_str(&size_str);
    }

    // --- Modification Date (optional) ---
    if options.print_mod_date {
        match metadata.modified() {
            Ok(mod_time) => {
                let date_str = format!(" [{}]", format_date(mod_time));
                line.push_str(&date_str);
            }
            Err(e) => {
                eprintln!(
                    "Warning: Could not get modification date for {:?}: {}",
                    path, e
                );
            }
        }
    }

    Ok(line)
}

fn has_pattern_filter(options: &TreeOptions) -> bool {
    // since we look for a valid pattern or no empty exclude pattern
    // ie evals to true of either inclusion or exclusion pattern is applied
    //  options.pattern_glob.is_some() || !options.exclude_patterns.is_empty()
    !options.pattern_glob.is_empty() || !options.exclude_patterns.is_empty()
}

fn dir_matches_pattern(path: &Path, options: &TreeOptions) -> bool {
    if !options.match_dirs {
        return false;
    }

    let name = match path.file_name().map(glob_text) {
        Some(n) => n,
        None => return false,
    };

    options
        .pattern_glob
        .iter()
        .any(|pattern| pattern.matches(&name))
}

#[allow(clippy::too_many_arguments)]
pub fn traverse_directory<P: AsRef<Path>, W: Write>(
    writer: &mut W,
    root_path: P,
    current_path: &Path,
    options: &TreeOptions,
    depth: usize,
    stats: &mut (u64, u64),
    indent_state: &[bool],
    icon_manager: &IconManager,
    parent_matched: bool,
    gitignore_rules: &GitignoreRules,
) -> std::io::Result<bool> {
    let walk = Walk {
        root: root_path.as_ref(),
        options,
        icons: options.icons.then_some(icon_manager),
    };
    walk.run(
        writer,
        current_path,
        depth,
        stats,
        indent_state,
        parent_matched,
        gitignore_rules,
    )
}

struct Walk<'a> {
    root: &'a Path,
    options: &'a TreeOptions,
    icons: Option<&'a IconManager>,
}

impl Walk<'_> {
    fn prune(&self) -> bool {
        self.options.prune
            && !self.options.dir_only
            && (has_pattern_filter(self.options) || self.options.gitignore)
    }

    fn raw_entries(&self, path: &Path, depth: usize) -> io::Result<Vec<fs::DirEntry>> {
        let reader = fs::read_dir(path)?;
        if self
            .options
            .level
            .is_some_and(|limit| depth >= limit as usize)
        {
            return Ok(Vec::new());
        }
        let mut entries = Vec::new();
        for (index, result) in (0u64..).zip(reader) {
            if let Err(error) = &result {
                eprintln!("Warning: Could not read entry in {path:?}: {error}");
            }
            if depth > 0 && self.options.file_limit.is_some_and(|limit| index >= limit) {
                return Ok(Vec::new());
            }
            if let Ok(entry) = result {
                entries.push(entry);
            }
        }
        Ok(entries)
    }

    fn prepare(
        &self,
        raw: Vec<fs::DirEntry>,
        depth: usize,
        matched: bool,
        rules: &GitignoreRules,
    ) -> io::Result<Vec<EntryInfo>> {
        let options = self.options;
        let mut entries = Vec::new();
        for entry in raw {
            if let Some(info) = read_entry(
                &entry,
                options,
                matched,
                rules,
                self.root,
                fs::DirEntry::file_type,
            )? {
                entries.push(info);
            }
        }
        entries.sort_by(|a, b| {
            if options.dirs_first && a.targets_dir != b.targets_dir {
                return b.targets_dir.cmp(&a.targets_dir);
            }
            let by_name = || a.path.file_name().cmp(&b.path.file_name());
            let order = if options.sort_by_time {
                let time = |info: &EntryInfo| info.metadata.modified().unwrap_or(UNIX_EPOCH);
                time(a).cmp(&time(b)).then_with(by_name)
            } else {
                by_name()
            };
            if options.reverse {
                order.reverse()
            } else {
                order
            }
        });
        if self.prune() {
            for info in &mut entries {
                if info.metadata.is_dir() {
                    info.children = self.children(&info.path, depth, rules)?.0;
                }
            }
            entries.retain(|info| {
                !info.metadata.is_dir()
                    || !info.children.is_empty()
                    || dir_matches_pattern(&info.path, options)
            });
        }
        Ok(entries)
    }

    fn children(
        &self,
        path: &Path,
        depth: usize,
        rules: &GitignoreRules,
    ) -> io::Result<(Vec<EntryInfo>, Option<GitignoreRules>)> {
        if self
            .options
            .level
            .is_some_and(|limit| depth + 1 >= limit as usize)
        {
            return Ok((Vec::new(), None));
        }
        let raw = self.raw_entries(path, depth + 1)?;
        if raw.is_empty() {
            return Ok((Vec::new(), None));
        }
        let nested = if self.options.gitignore {
            rules.extend_with_dir(path, self.root)
        } else {
            None
        };
        let entries = self.prepare(
            raw,
            depth + 1,
            dir_matches_pattern(path, self.options),
            nested.as_ref().unwrap_or(rules),
        )?;
        Ok((entries, nested))
    }

    #[allow(clippy::too_many_arguments)]
    fn run(
        &self,
        writer: &mut impl Write,
        path: &Path,
        depth: usize,
        stats: &mut (u64, u64),
        indent: &[bool],
        matched: bool,
        rules: &GitignoreRules,
    ) -> io::Result<bool> {
        let raw = self.raw_entries(path, depth)?;
        let entries = self.prepare(raw, depth, matched, rules)?;
        let found = !entries.is_empty();
        let mut indent = indent
            .iter()
            .map(|&last| {
                if last {
                    IndentState::IsParentLast
                } else {
                    IndentState::Normal
                }
            })
            .collect();
        self.emit(writer, entries, depth, stats, &mut indent, matched, rules)?;
        Ok(found)
    }

    #[allow(clippy::too_many_arguments)]
    fn emit(
        &self,
        writer: &mut impl Write,
        entries: Vec<EntryInfo>,
        depth: usize,
        stats: &mut (u64, u64),
        indent: &mut Vec<IndentState>,
        has_parent_matches: bool,
        rules: &GitignoreRules,
    ) -> io::Result<()> {
        let count = entries.len();
        for (i, info) in entries.into_iter().enumerate() {
            let last = i + 1 == count;
            let this_entry_matches = if info.metadata.is_dir() {
                dir_matches_pattern(&info.path, self.options)
            } else {
                info.path.file_name().is_some_and(|name| {
                    let name = glob_text(name);
                    self.options
                        .pattern_glob
                        .iter()
                        .any(|pattern| pattern.matches(&name))
                })
            };
            let line = format_entry_line(
                &info,
                self.options,
                indent,
                last,
                this_entry_matches,
                has_parent_matches,
                self.icons,
            )?;
            writeln!(writer, "{line}")?;
            if info.targets_dir {
                stats.0 += 1;
            } else {
                stats.1 += 1;
            }
            if !info.metadata.is_dir()
                || self
                    .options
                    .level
                    .is_some_and(|limit| depth + 1 >= limit as usize)
            {
                continue;
            }
            let next_indent = if last {
                IndentState::IsParentLast
            } else if has_parent_matches && !self.options.no_color {
                IndentState::Highlight
            } else {
                IndentState::Normal
            };
            indent.push(next_indent);
            let child_matches = has_parent_matches || this_entry_matches;
            if self.prune() {
                self.emit(
                    writer,
                    info.children,
                    depth + 1,
                    stats,
                    indent,
                    child_matches,
                    rules,
                )?;
            } else {
                let (children, nested) = self.children(&info.path, depth, rules)?;
                self.emit(
                    writer,
                    children,
                    depth + 1,
                    stats,
                    indent,
                    child_matches,
                    nested.as_ref().unwrap_or(rules),
                )?;
            }
            indent.pop();
        }
        Ok(())
    }
}

pub fn list_directory<P: AsRef<Path>>(path: P, options: &TreeOptions) -> std::io::Result<()> {
    if options.from_file {
        list_from_input(path.as_ref(), options)
    } else {
        list_from_filesystem(path.as_ref(), options)
    }
}

/// Lists the directory structure and returns it as a String instead of writing to stdout.
///
/// # Arguments
/// * `path` - The path to list
/// * `options` - TreeOptions to control the output format
///
/// # Returns
/// * `Ok(String)` - The formatted directory tree as a string
/// * `Err(io::Error)` - If an error occurs during traversal
///
/// # Example
/// ```rust,no_run
/// use rust_tree::rust_tree::options::TreeOptions;
/// use rust_tree::rust_tree::traversal::list_directory_as_string;
///
/// let options = TreeOptions {
///     all_files: false,
///     level: None,
///     full_path: false,
///     dir_only: false,
///     no_indent: false,
///     print_size: false,
///     human_readable: false,
///     pattern_glob: vec![],
///     match_dirs: false,
///     exclude_patterns: vec![],
///     color: false,
///     no_color: false,
///     ascii: false,
///     sort_by_time: false,
///     reverse: false,
///     print_mod_date: false,
///     output_file: None,
///     file_limit: None,
///     dirs_first: false,
///     classify: false,
///     no_report: false,
///     print_permissions: false,
///     from_file: false,
///     icons: false,
///     prune: false,
///     gitignore: false,
/// };
/// let tree_output = list_directory_as_string(".", &options).unwrap();
/// ```
pub fn list_directory_as_string<P: AsRef<Path>>(
    path: P,
    options: &TreeOptions,
) -> std::io::Result<String> {
    let mut buffer = Vec::new();

    if options.from_file {
        display_virtual_tree_with_writer(
            load_listing(path.as_ref(), options)?,
            options,
            &mut buffer,
        )?;
    } else {
        list_from_filesystem_with_writer(path.as_ref(), options, &mut buffer)?;
    }

    String::from_utf8(buffer).map_err(|e| io::Error::new(io::ErrorKind::InvalidData, e))
}

fn create_writer(options: &TreeOptions) -> std::io::Result<Box<dyn Write>> {
    match &options.output_file {
        Some(filename) => {
            let file = OpenOptions::new()
                .write(true)
                .create(true)
                .truncate(true)
                .open(filename)?;
            Ok(Box::new(BufWriter::new(file)))
        }
        None => Ok(Box::new(BufWriter::new(io::stdout()))),
    }
}

fn list_from_input(input_path: &Path, options: &TreeOptions) -> std::io::Result<()> {
    let tree = load_listing(input_path, options)?;
    display_virtual_tree_with_writer(tree, options, create_writer(options)?)
}

fn load_listing(input_path: &Path, options: &TreeOptions) -> io::Result<VirtualTree> {
    let lines = read_file_listing(input_path)?;
    Ok(build_virtual_tree(parse_file_listing(lines), options))
}

fn list_from_filesystem(current_path: &Path, options: &TreeOptions) -> std::io::Result<()> {
    if options.output_file.is_some() || options.full_path {
        fs::read_dir(current_path)?;
    }
    let writer = create_writer(options)?;
    list_from_filesystem_with_writer(current_path, options, writer)
}

fn list_from_filesystem_with_writer<W: Write>(
    current_path: &Path,
    options: &TreeOptions,
    mut writer: W,
) -> std::io::Result<()> {
    let display_path = if options.full_path {
        current_path.display().to_string()
    } else {
        current_path
            .file_name()
            .unwrap_or(current_path.as_os_str())
            .to_string_lossy()
            .into_owned()
    };
    writeln!(writer, "{display_path}")?;

    let mut stats = (0, 0); // (directories, files)

    // Create icon manager if icons are enabled
    let icon_manager = options.icons.then(IconManager::new);

    let gitignore_rules = if options.gitignore {
        GitignoreRules::load_for_root(current_path)
    } else {
        GitignoreRules::new()
    };

    Walk {
        root: current_path,
        options,
        icons: icon_manager.as_ref(),
    }
    .run(
        &mut writer,
        current_path,
        0,
        &mut stats,
        &[],
        false,
        &gitignore_rules,
    )?;

    if !options.no_report {
        let dir_str = if stats.0 == 1 {
            "directory"
        } else {
            "directories"
        };
        if options.dir_only {
            writeln!(writer, "\n{} {}", stats.0, dir_str)?;
        } else {
            let file_str = if stats.1 == 1 { "file" } else { "files" };
            writeln!(
                writer,
                "\n{} {}, {} {}",
                stats.0, dir_str, stats.1, file_str
            )?;
        }
    }

    writer.flush()?;
    Ok(())
}

fn display_virtual_tree_with_writer<W: Write>(
    virtual_tree: VirtualTree,
    options: &TreeOptions,
    mut writer: W,
) -> std::io::Result<()> {
    use std::collections::HashMap;

    writeln!(writer, "{}", virtual_tree.root_name)?;

    // Build hierarchy
    let mut children: HashMap<String, Vec<&FileEntry>> = HashMap::new();

    for entry in &virtual_tree.entries {
        if entry.path.is_empty() {
            continue;
        }

        let parent = if let Some(pos) = entry.path.rfind('/') {
            entry.path[..pos].to_string()
        } else {
            String::new()
        };

        children.entry(parent).or_default().push(entry);
    }

    // Sort entries in each directory
    for child_list in children.values_mut() {
        child_list.sort_by(|a, b| {
            // --dirs-first groups regardless of sort direction; the filesystem
            // renderer reverses within each group, so do the same here.
            if options.dirs_first && a.is_dir != b.is_dir {
                return if a.is_dir {
                    std::cmp::Ordering::Less
                } else {
                    std::cmp::Ordering::Greater
                };
            }
            let ordering = a.path.cmp(&b.path);
            if options.reverse {
                ordering.reverse()
            } else {
                ordering
            }
        });
    }

    let mut stats = (0, 0); // (directories, files)

    // Create icon manager
    let icon_manager = options.icons.then(IconManager::new);

    // Display tree starting from root
    if let Some(root_children) = children.get("") {
        display_virtual_entries(
            &mut writer,
            root_children,
            &children,
            options,
            &mut stats,
            icon_manager.as_ref(),
        )?;
    }

    if !options.no_report {
        let dir_str = if stats.0 == 1 {
            "directory"
        } else {
            "directories"
        };
        if options.dir_only {
            writeln!(writer, "\n{} {}", stats.0, dir_str)?;
        } else {
            let file_str = if stats.1 == 1 { "file" } else { "files" };
            writeln!(
                writer,
                "\n{} {}, {} {}",
                stats.0, dir_str, stats.1, file_str
            )?;
        }
    }

    writer.flush()?;
    Ok(())
}

/// Children to descend into for a virtual directory, or `None` when
/// `--filelimit` says the directory has too many entries to expand.
fn virtual_children<'a, 'b>(
    entry: &FileEntry,
    all_children: &'a std::collections::HashMap<String, Vec<&'b FileEntry>>,
    options: &TreeOptions,
) -> Option<&'a [&'b FileEntry]> {
    let children = all_children.get(&entry.path)?;
    match options.file_limit {
        Some(limit) if children.len() as u64 > limit => None,
        _ => Some(children),
    }
}

fn collect_virtual_entries<'a>(
    entries: &[&'a FileEntry],
    all_children: &std::collections::HashMap<String, Vec<&'a FileEntry>>,
    options: &TreeOptions,
    depth: usize,
    matched: bool,
    visible: &mut Vec<(&'a FileEntry, usize, bool)>,
) -> io::Result<()> {
    if options.level.is_some_and(|limit| depth >= limit as usize) {
        return Ok(());
    }
    let prune = options.prune && has_pattern_filter(options) && !options.dir_only;
    let mut previous: Option<usize> = None;
    for &entry in entries {
        if should_skip_virtual_entry(entry, options, matched)? {
            continue;
        }
        let index = visible.len();
        visible.push((entry, depth, true));
        if entry.is_dir {
            let child_matched = dir_matches_pattern(Path::new(&entry.path), options);
            if let Some(children) = virtual_children(entry, all_children, options) {
                collect_virtual_entries(
                    children,
                    all_children,
                    options,
                    depth + 1,
                    child_matched,
                    visible,
                )?;
            }
            if prune && !child_matched && visible.len() == index + 1 {
                visible.pop();
                continue;
            }
        }
        if let Some(sibling) = previous.replace(index) {
            visible[sibling].2 = false;
        }
    }
    Ok(())
}

fn display_virtual_entries<W: Write>(
    writer: &mut W,
    entries: &[&FileEntry],
    all_children: &std::collections::HashMap<String, Vec<&FileEntry>>,
    options: &TreeOptions,
    stats: &mut (u32, u32),
    icons: Option<&IconManager>,
) -> io::Result<()> {
    let mut visible = Vec::new();
    collect_virtual_entries(entries, all_children, options, 0, false, &mut visible)?;
    let mut indent = Vec::new();
    for (entry, depth, last) in visible {
        indent.truncate(depth);
        let size = match entry.size {
            Some(0) if entry.is_dir && all_children.contains_key(&entry.path) => None,
            size => size,
        };
        display_virtual_entry(writer, entry, size, options, &indent, last, icons)?;
        if entry.is_dir {
            stats.0 += 1;
            indent.push(!last);
        } else {
            stats.1 += 1;
        }
    }
    Ok(())
}

fn display_virtual_entry<W: Write>(
    writer: &mut W,
    entry: &FileEntry,
    size: Option<u64>,
    options: &TreeOptions,
    indent_state: &[bool],
    is_last: bool,
    icon_manager: Option<&IconManager>,
) -> std::io::Result<()> {
    // Build prefix
    let mut prefix = String::new();
    if !options.no_indent {
        for &has_sibling in indent_state {
            if options.ascii {
                prefix.push_str(if has_sibling { "|   " } else { "    " });
            } else {
                prefix.push_str(if has_sibling { "│   " } else { "    " });
            }
        }

        if options.ascii {
            prefix.push_str(if is_last { "`-- " } else { "|-- " });
        } else {
            prefix.push_str(if is_last { "└── " } else { "├── " });
        }
    }

    // Get filename
    let filename = if let Some(pos) = entry.path.rfind('/') {
        &entry.path[pos + 1..]
    } else {
        &entry.path
    };

    // Build display name
    let mut display_name = if options.full_path {
        entry.path.clone()
    } else {
        filename.to_string()
    };

    // Add icon if enabled
    if let Some(icon_manager) = icon_manager {
        let path = Path::new(&entry.path);
        let icon = icon_manager.get_icon_for_entry(path, entry.is_dir);
        display_name = format!("{icon} {display_name}");
    }

    // Colorize the name before metadata is attached, so the size and classify
    // markers stay outside the escape sequence (matches format_entry_line).
    if !options.no_color && options.color {
        display_name = colorize_virtual_path(Path::new(&entry.path), entry.is_dir, &display_name);
    }

    // Add file type indicator
    if options.classify && entry.is_dir {
        display_name.push('/');
    }

    // Add size if requested
    if options.print_size || options.human_readable {
        if let Some(size) = size {
            let size_str = if options.human_readable {
                bytes_to_human_readable(size)
            } else {
                size.to_string()
            };
            display_name = format!("[{size_str}]  {display_name}");
        }
    }

    writeln!(writer, "{prefix}{display_name}")?;
    Ok(())
}

fn should_skip_virtual_entry(
    entry: &FileEntry,
    options: &TreeOptions,
    parent_matched: bool,
) -> std::io::Result<bool> {
    let filename = if let Some(pos) = entry.path.rfind('/') {
        &entry.path[pos + 1..]
    } else {
        &entry.path
    };

    let is_hidden = filename.starts_with('.');
    if !options.all_files && is_hidden {
        return Ok(true);
    }

    for exclude_pattern in &options.exclude_patterns {
        if exclude_pattern.matches(filename) {
            return Ok(true);
        }
    }

    if entry.is_dir {
        return Ok(false);
    }

    if !parent_matched && !options.pattern_glob.is_empty() {
        let matches_any = options.pattern_glob.iter().any(|p| p.matches(filename));

        if !matches_any {
            return Ok(true);
        }
    }

    Ok(options.dir_only)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn type_lookup_errors_skip_entries_with_ignore_rules_or_dir_only() {
        let root = tempfile::tempdir().unwrap();
        let path = root.path();
        fs::write(path.join(".gitignore"), "*.log").unwrap();
        fs::write(path.join("unreadable"), "").unwrap();
        fs::create_dir(path.join("sibling")).unwrap();
        let rules = GitignoreRules::load_for_root(path);
        let empty = GitignoreRules::new();
        let lookup = |entry: &fs::DirEntry| {
            if entry.file_name() == "unreadable" {
                Err(io::ErrorKind::PermissionDenied.into())
            } else {
                entry.file_type()
            }
        };
        let ignore = TreeOptions {
            gitignore: true,
            ..Default::default()
        };
        let directories = TreeOptions {
            dir_only: true,
            ..Default::default()
        };
        for (options, rules) in [(&ignore, &rules), (&directories, &empty)] {
            let mut visible = Vec::new();
            for entry in fs::read_dir(path).unwrap() {
                let entry = entry.unwrap();
                let info = read_entry(&entry, options, false, rules, path, lookup).unwrap();
                if let Some(info) = info {
                    visible.push(info.path);
                }
            }
            assert_eq!(visible, [path.join("sibling")]);

            assert!(list_directory_as_string(path.join("missing"), options).is_err());
            let mut full = &mut [][..];
            assert!(list_from_filesystem_with_writer(path, options, &mut full).is_err());
        }

        let unreadable = fs::read_dir(path)
            .unwrap()
            .map(Result::unwrap)
            .find(|entry| entry.file_name() == "unreadable")
            .unwrap();
        for options in [&TreeOptions::default(), &ignore] {
            let result = read_entry(&unreadable, options, false, &empty, path, lookup);
            assert!(matches!(result, Err(e) if e.kind() == io::ErrorKind::PermissionDenied));
        }
    }
}
