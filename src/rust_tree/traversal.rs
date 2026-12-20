use std::fs;
use std::fs::OpenOptions;
use std::io;
use std::io::{BufWriter, Write};
use std::path::Path;
use std::time::{SystemTime, UNIX_EPOCH};

// Add import for Unix permissions
#[cfg(unix)]
use std::os::unix::fs::PermissionsExt;

use crate::rust_tree::display::name_style;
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

fn is_excluded(options: &TreeOptions, name: &str, relative_path: &Path) -> bool {
    let path_options = glob::MatchOptions {
        require_literal_separator: true,
        ..glob::MatchOptions::new()
    };
    options.exclude_patterns.iter().any(|pattern| {
        pattern.matches(name)
            || (pattern.as_str().contains(std::path::is_separator)
                && pattern.matches_with(&glob_text(relative_path.as_os_str()), path_options))
    })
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
    let path = entry.path();
    let relative_path = || path.strip_prefix(root).unwrap_or(&path);
    if !options.exclude_patterns.is_empty() && is_excluded(options, &name, relative_path()) {
        return Ok(None);
    }
    let file_type = match lookup_type(entry) {
        Ok(file_type) => file_type,
        Err(error) if options.dir_only || !rules.is_empty() => {
            eprintln!("Warning: Could not get file type for {path:?}: {error}");
            return Ok(None);
        }
        Err(error) => return Err(error),
    };
    if !rules.is_empty() && rules.is_ignored(relative_path(), file_type.is_dir()) {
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

struct Names<'a> {
    icons: Option<&'a IconManager>,
    highlight: bool,
}

impl Names<'_> {
    fn render(
        &self,
        options: &TreeOptions,
        path: &Path,
        filename: &std::ffi::OsStr,
        targets_dir: bool,
        file_type: Option<fs::FileType>,
    ) -> String {
        let text = if options.full_path {
            path.as_os_str()
        } else {
            filename
        }
        .to_string_lossy();
        let display = if let Some(icons) = self.icons {
            let icon = icons.get_icon_for_entry(path, targets_dir);
            format!("{icon} {text}")
        } else {
            text.into_owned()
        };
        if options.no_color {
            return display;
        }
        let is_dir = file_type.map_or(targets_dir, |ft| ft.is_dir());
        let style = if options.color {
            name_style(path, is_dir, file_type)
        } else {
            ansi_term::Style::new()
        };
        let underline = self.highlight && (!is_dir || options.match_dirs) && {
            let name = glob_text(filename);
            options.pattern_glob.iter().any(|p| p.matches(&name))
        };
        if underline && (self.icons.is_some() || options.full_path) {
            let name = filename.to_string_lossy();
            if let Some(prefix) = display
                .strip_suffix(name.as_ref())
                .filter(|s| !s.is_empty())
            {
                return format!(
                    "{}{}",
                    style.paint(prefix),
                    style.underline().paint(name.as_ref())
                );
            }
        }
        if underline {
            style.underline().paint(display).to_string()
        } else if style.is_plain() {
            display
        } else {
            style.paint(display).to_string()
        }
    }
}

fn format_entry_line(
    info: &EntryInfo,
    options: &TreeOptions,
    indent_state: &[bool],
    is_last: bool,
    names: &Names,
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
        for &is_parent_last in indent_state.iter() {
            if is_parent_last {
                line.push_str("    ");
            } else {
                let vertical_line = if options.ascii { "|   " } else { "│   " };
                line.push_str(vertical_line);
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
    line.push_str(line_prefix);

    line.push_str(&names.render(
        options,
        path,
        path.file_name().unwrap_or_default(),
        info.targets_dir,
        Some(file_type),
    ));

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
        names: Names {
            icons: options.icons.then_some(icon_manager),
            highlight: false,
        },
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
    names: Names<'a>,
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
        self.emit(writer, entries, depth, stats, &mut indent.to_vec(), rules)?;
        Ok(found)
    }

    fn emit(
        &self,
        writer: &mut impl Write,
        entries: Vec<EntryInfo>,
        depth: usize,
        stats: &mut (u64, u64),
        indent: &mut Vec<bool>,
        rules: &GitignoreRules,
    ) -> io::Result<()> {
        let count = entries.len();
        for (i, info) in entries.into_iter().enumerate() {
            let last = i + 1 == count;
            let line = format_entry_line(&info, self.options, indent, last, &self.names)?;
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
            indent.push(last);
            if self.prune() {
                self.emit(writer, info.children, depth + 1, stats, indent, rules)?;
            } else {
                let (children, nested) = self.children(&info.path, depth, rules)?;
                self.emit(
                    writer,
                    children,
                    depth + 1,
                    stats,
                    indent,
                    nested.as_ref().unwrap_or(rules),
                )?;
            }
            indent.pop();
        }
        Ok(())
    }
}

pub fn list_directory<P: AsRef<Path>>(path: P, options: &TreeOptions) -> std::io::Result<()> {
    list_with_highlight(path.as_ref(), options, false)
}

pub(super) fn list_with_highlight(
    path: &Path,
    options: &TreeOptions,
    highlight: bool,
) -> io::Result<()> {
    let highlight = highlight && !options.pattern_glob.is_empty();
    if options.from_file {
        let tree = load_listing(path, options)?;
        display_virtual_tree_with_writer(tree, options, create_writer(options)?, highlight)
    } else {
        if options.output_file.is_some() || options.full_path {
            fs::read_dir(path)?;
        }
        list_from_filesystem_with_writer(path, options, create_writer(options)?, highlight)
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
            false,
        )?;
    } else {
        list_from_filesystem_with_writer(path.as_ref(), options, &mut buffer, false)?;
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

fn load_listing(input_path: &Path, options: &TreeOptions) -> io::Result<VirtualTree> {
    let lines = read_file_listing(input_path)?;
    Ok(build_virtual_tree(parse_file_listing(lines), options))
}

fn list_from_filesystem_with_writer<W: Write>(
    current_path: &Path,
    options: &TreeOptions,
    mut writer: W,
    highlight: bool,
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
        names: Names {
            icons: icon_manager.as_ref(),
            highlight,
        },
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
    highlight: bool,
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
            &Names {
                icons: icon_manager.as_ref(),
                highlight,
            },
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

fn virtual_name(entry: &FileEntry) -> &str {
    // Imported listings can contain literal "." and ".." directory names.
    entry.path.rsplit('/').next().unwrap_or_default()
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
            let child_matched = options.match_dirs && {
                let filename = virtual_name(entry);
                options.pattern_glob.iter().any(|p| p.matches(filename))
            };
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
    names: &Names,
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
        display_virtual_entry(writer, entry, size, options, &indent, last, names)?;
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
    names: &Names,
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

    let mut display_name = names.render(
        options,
        Path::new(&entry.path),
        virtual_name(entry).as_ref(),
        entry.is_dir,
        None,
    );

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
    let filename = virtual_name(entry);

    let is_hidden = filename.starts_with('.');
    if !options.all_files && is_hidden {
        return Ok(true);
    }

    if is_excluded(options, filename, Path::new(&entry.path)) {
        return Ok(true);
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
            assert!(list_from_filesystem_with_writer(path, options, &mut full, false).is_err());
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
