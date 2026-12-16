use glob::{MatchOptions, Pattern};
use std::borrow::Cow;
use std::ffi::OsStr;
use std::fs;
use std::io::Read;
use std::path::{Path, PathBuf};

const MATCH_OPTIONS: MatchOptions = MatchOptions {
    case_sensitive: !cfg!(any(target_os = "macos", target_os = "windows")),
    require_literal_separator: true,
    require_literal_leading_dot: false,
};

#[derive(Clone)]
struct GitignoreRule {
    pattern: Pattern,
    negated: bool,
    dir_only: bool,
    source_dir: PathBuf,
}

pub struct GitignoreRules {
    rules: Vec<GitignoreRule>,
}

pub(super) fn glob_text(name: &OsStr) -> Cow<'_, str> {
    if let Some(text) = name.to_str() {
        return Cow::Borrowed(text);
    }
    // NUL cannot occur in filenames. Wildcards can consume an invalid byte
    // without also matching it as a literal Unicode replacement character.
    let mut bytes = name.as_encoded_bytes().to_vec();
    let mut rest = bytes.as_mut_slice();
    while let Err(error) = std::str::from_utf8(rest) {
        rest = &mut rest[error.valid_up_to()..];
        rest[0] = 0;
        rest = &mut rest[1..];
    }
    Cow::Owned(String::from_utf8(bytes).expect("all invalid bytes replaced"))
}

fn parse_line(line: &str, source_dir: &Path) -> Option<GitignoreRule> {
    let mut trimmed = line;
    while let Some(before) = trimmed.strip_suffix(' ') {
        if before.bytes().rev().take_while(|&b| b == b'\\').count() % 2 == 1 {
            break;
        }
        trimmed = before;
    }
    if trimmed.is_empty() || trimmed.starts_with('#') || trimmed.contains('\0') {
        return None;
    }

    let (negated, s) = match trimmed.strip_prefix('!') {
        Some(rest) => (true, rest),
        None => (false, trimmed),
    };

    let (dir_only, s) = match s.strip_suffix('/') {
        Some(rest) => (true, rest),
        None => (false, s),
    };

    let (has_leading_slash, s) = match s.strip_prefix('/') {
        Some(rest) => (true, rest),
        None => (false, s),
    };

    if s.is_empty() {
        return None;
    }
    let s = if s.starts_with(r"\!") || s.starts_with(r"\#") {
        &s[1..]
    } else {
        s
    };
    let anchored = has_leading_slash || s.contains('/');
    let mut glob = String::new();
    if !anchored {
        glob.push_str("**/");
    }
    let mut chars = s.chars().peekable();
    while let Some(ch) = chars.next() {
        if ch == '\\' {
            if let Some(escaped) = chars.next_if(|&c| c == '\\' || c == ' ') {
                glob.push(escaped);
                continue;
            }
        }
        glob.push(ch);
    }
    let pattern = Pattern::new(&glob).ok()?;

    Some(GitignoreRule {
        pattern,
        negated,
        dir_only,
        source_dir: source_dir.to_path_buf(),
    })
}

fn open_ignore_file(path: &Path) -> Option<(fs::File, u64)> {
    if !path.is_file() {
        return None;
    }
    let file = fs::File::open(path).ok()?;
    let metadata = file.metadata().ok()?;
    metadata.is_file().then_some((file, metadata.len()))
}

fn read_ignore_file(
    path: &Path,
    mut open: impl FnMut(&Path) -> Option<(fs::File, u64)>,
) -> Option<String> {
    for _ in 0..2 {
        let (file, size) = open(path)?;
        let mut bytes = Vec::new();
        // Check for growth before decoding, since the probe can split a UTF-8 character.
        file.take(size.saturating_add(1))
            .read_to_end(&mut bytes)
            .ok()?;
        if bytes.len() as u64 <= size {
            return String::from_utf8(bytes).ok();
        }
    }
    eprintln!("Warning: Skipping {path:?} because it kept growing while being read");
    None
}

fn load_ignore_file(path: &Path, source_dir: &Path) -> Vec<GitignoreRule> {
    let Some(content) = read_ignore_file(path, open_ignore_file) else {
        return Vec::new();
    };
    content
        .strip_prefix('\u{feff}')
        .unwrap_or(&content)
        .lines()
        .filter_map(|line| parse_line(line, source_dir))
        .collect()
}

impl Default for GitignoreRules {
    fn default() -> Self {
        Self::new()
    }
}

impl GitignoreRules {
    pub fn new() -> Self {
        Self { rules: Vec::new() }
    }

    pub fn load_for_root(root_path: &Path) -> Self {
        let mut rules = Vec::new();
        for name in &[".gitignore", ".ignore"] {
            let file_path = root_path.join(name);
            rules.extend(load_ignore_file(&file_path, Path::new("")));
        }
        Self { rules }
    }

    pub fn extend_with_dir(&self, dir_path: &Path, root_path: &Path) -> Option<Self> {
        let rel_source = dir_path.strip_prefix(root_path).unwrap_or(dir_path);
        let mut new_rules = Vec::new();
        for name in &[".gitignore", ".ignore"] {
            let file_path = dir_path.join(name);
            new_rules.extend(load_ignore_file(&file_path, rel_source));
        }
        if new_rules.is_empty() {
            return None;
        }
        let mut rules = self.rules.clone();
        rules.append(&mut new_rules);
        Some(Self { rules })
    }

    pub fn is_ignored(&self, rel_path: &Path, is_dir: bool) -> bool {
        let mut ignored = false;
        for rule in &self.rules {
            if rule.dir_only && !is_dir {
                continue;
            }
            let Ok(match_path) = rel_path.strip_prefix(&rule.source_dir) else {
                continue;
            };
            let text = glob_text(match_path.as_os_str());
            if rule.pattern.matches_with(&text, MATCH_OPTIONS) {
                ignored = !rule.negated;
            }
        }
        ignored
    }

    pub fn is_empty(&self) -> bool {
        self.rules.is_empty()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn glob_star_star_matches_zero_segments() {
        assert!(Pattern::new("**/*.log")
            .unwrap()
            .matches_path_with(Path::new("foo.log"), MATCH_OPTIONS));
        assert!(Pattern::new("**/build")
            .unwrap()
            .matches_path_with(Path::new("build"), MATCH_OPTIONS));
    }

    #[test]
    fn glob_star_star_matches_multiple_segments() {
        assert!(Pattern::new("**/*.log")
            .unwrap()
            .matches_path_with(Path::new("a/b/foo.log"), MATCH_OPTIONS));
        assert!(Pattern::new("**/build")
            .unwrap()
            .matches_path_with(Path::new("src/build"), MATCH_OPTIONS));
    }

    #[test]
    fn parse_simple_pattern() {
        let rule = parse_line("*.log", Path::new("")).unwrap();
        assert!(!rule.negated);
        assert!(!rule.dir_only);
        assert!(rule
            .pattern
            .matches_path_with(Path::new("foo.log"), MATCH_OPTIONS));
        assert!(rule
            .pattern
            .matches_path_with(Path::new("a/b/foo.log"), MATCH_OPTIONS));
    }

    #[test]
    fn parse_dir_only_pattern() {
        let rule = parse_line("build/", Path::new("")).unwrap();
        assert!(!rule.negated);
        assert!(rule.dir_only);
        assert!(rule
            .pattern
            .matches_path_with(Path::new("build"), MATCH_OPTIONS));
    }

    #[test]
    fn parse_anchored_leading_slash() {
        let rule = parse_line("/build", Path::new("")).unwrap();
        assert!(!rule.negated);
        assert!(!rule.dir_only);
        assert!(rule
            .pattern
            .matches_path_with(Path::new("build"), MATCH_OPTIONS));
        assert!(!rule
            .pattern
            .matches_path_with(Path::new("src/build"), MATCH_OPTIONS));
    }

    #[test]
    fn parse_anchored_contains_slash() {
        let rule = parse_line("src/generated", Path::new("")).unwrap();
        assert!(rule
            .pattern
            .matches_path_with(Path::new("src/generated"), MATCH_OPTIONS));
        assert!(!rule
            .pattern
            .matches_path_with(Path::new("other/src/generated"), MATCH_OPTIONS));
    }

    #[test]
    fn parse_negated_pattern() {
        let rule = parse_line("!*.log", Path::new("")).unwrap();
        assert!(rule.negated);
        assert!(!rule.dir_only);
    }

    #[test]
    fn parse_negated_dir_only() {
        let rule = parse_line("!build/", Path::new("")).unwrap();
        assert!(rule.negated);
        assert!(rule.dir_only);
    }

    #[test]
    fn parse_comment_and_blank_lines() {
        assert!(parse_line("# comment", Path::new("")).is_none());
        assert!(parse_line("", Path::new("")).is_none());
        assert!(parse_line("   ", Path::new("")).is_none());
    }

    #[test]
    fn parse_trailing_whitespace_stripped() {
        let rule = parse_line("*.log   ", Path::new("")).unwrap();
        assert!(rule
            .pattern
            .matches_path_with(Path::new("foo.log"), MATCH_OPTIONS));
        assert!(!rule
            .pattern
            .matches_path_with(Path::new("foo.log   "), MATCH_OPTIONS));
    }

    #[test]
    fn is_ignored_last_match_wins() {
        let rules = GitignoreRules {
            rules: vec![
                parse_line("*.log", Path::new("")).unwrap(),
                parse_line("!important.log", Path::new("")).unwrap(),
            ],
        };
        assert!(rules.is_ignored(Path::new("debug.log"), false));
        assert!(!rules.is_ignored(Path::new("important.log"), false));
    }

    #[test]
    fn is_ignored_dir_only_skips_files() {
        let rules = GitignoreRules {
            rules: vec![parse_line("build/", Path::new("")).unwrap()],
        };
        assert!(rules.is_ignored(Path::new("build"), true));
        assert!(!rules.is_ignored(Path::new("build"), false));
    }

    #[test]
    fn is_ignored_anchored_relative_to_source_dir() {
        let rules = GitignoreRules {
            rules: vec![parse_line("src/generated", Path::new("project")).unwrap()],
        };
        assert!(rules.is_ignored(Path::new("project/src/generated"), false));
        assert!(!rules.is_ignored(Path::new("other/src/generated"), false));
    }

    #[test]
    fn is_empty_with_no_rules() {
        let rules = GitignoreRules::new();
        assert!(rules.is_empty());
    }

    #[test]
    fn is_empty_with_rules() {
        let rules = GitignoreRules {
            rules: vec![parse_line("*.log", Path::new("")).unwrap()],
        };
        assert!(!rules.is_empty());
    }

    #[test]
    fn load_for_root_with_temp_dir() {
        let dir = tempfile::tempdir().unwrap();
        fs::write(dir.path().join(".gitignore"), "*.log\nbuild/\n").unwrap();
        let rules = GitignoreRules::load_for_root(dir.path());
        assert_eq!(rules.rules.len(), 2);
        assert!(rules.is_ignored(Path::new("foo.log"), false));
        assert!(rules.is_ignored(Path::new("build"), true));
        assert!(!rules.is_ignored(Path::new("build"), false));
    }

    #[test]
    fn load_for_root_reads_ignore_file() {
        let dir = tempfile::tempdir().unwrap();
        fs::write(dir.path().join(".ignore"), "secret/\n").unwrap();
        let rules = GitignoreRules::load_for_root(dir.path());
        assert_eq!(rules.rules.len(), 1);
        assert!(rules.is_ignored(Path::new("secret"), true));
    }

    #[test]
    fn extend_with_dir_adds_child_rules() {
        let dir = tempfile::tempdir().unwrap();
        let child = dir.path().join("sub");
        fs::create_dir(&child).unwrap();
        fs::write(dir.path().join(".gitignore"), "*.log\n").unwrap();
        fs::write(child.join(".gitignore"), "*.tmp\n").unwrap();

        let root_rules = GitignoreRules::load_for_root(dir.path());
        assert_eq!(root_rules.rules.len(), 1);

        let extended = root_rules.extend_with_dir(&child, dir.path()).unwrap();
        assert_eq!(extended.rules.len(), 2);
        assert!(extended.is_ignored(Path::new("foo.log"), false));
        assert!(!extended.is_ignored(Path::new("bar.tmp"), false));
        assert!(extended.is_ignored(Path::new("sub/bar.tmp"), false));
    }

    #[test]
    fn extend_with_dir_returns_none_when_no_ignore_files() {
        let dir = tempfile::tempdir().unwrap();
        let child = dir.path().join("sub");
        fs::create_dir(&child).unwrap();

        let root_rules = GitignoreRules::load_for_root(dir.path());
        assert!(root_rules.extend_with_dir(&child, dir.path()).is_none());
    }

    #[test]
    fn case_sensitivity_matches_platform() {
        let pattern = Pattern::new("README").unwrap();
        let matches_lowercase = pattern.matches_path_with(Path::new("readme"), MATCH_OPTIONS);
        assert_eq!(
            matches_lowercase,
            cfg!(any(target_os = "macos", target_os = "windows"))
        );
    }

    #[test]
    fn load_for_root_no_files_returns_empty() {
        let dir = tempfile::tempdir().unwrap();
        let rules = GitignoreRules::load_for_root(dir.path());
        assert!(rules.is_empty());
    }

    #[test]
    fn complex_negation_scenario() {
        let rules = GitignoreRules {
            rules: vec![
                parse_line("*.log", Path::new("")).unwrap(),
                parse_line("!important.log", Path::new("")).unwrap(),
                parse_line("important.log", Path::new("")).unwrap(),
            ],
        };
        assert!(rules.is_ignored(Path::new("important.log"), false));
        assert!(rules.is_ignored(Path::new("debug.log"), false));
    }

    #[test]
    fn anchored_dir_only_combined() {
        let rule = parse_line("src/generated/", Path::new("")).unwrap();
        assert!(rule.dir_only);
        assert!(rule
            .pattern
            .matches_path_with(Path::new("src/generated"), MATCH_OPTIONS));
    }

    #[test]
    fn growing_ignore_file_retries_once_before_skipping() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join(".ignore");
        for keep_growing in [false, true] {
            fs::write(&path, "*.log\n").unwrap();
            let mut attempts = 0;
            let content = read_ignore_file(&path, |path| {
                use std::io::Write;
                let snapshot = open_ignore_file(path)?;
                attempts += 1;
                if attempts == 1 || keep_growing {
                    let mut writer = fs::OpenOptions::new().append(true).open(path).unwrap();
                    writeln!(writer, "π.tmp").unwrap();
                }
                Some(snapshot)
            });
            assert_eq!(attempts, 2);
            assert_eq!(
                content.as_deref(),
                (!keep_growing).then_some("*.log\nπ.tmp\n")
            );
        }
    }

    #[cfg(unix)]
    #[test]
    fn paired_backslashes_before_spaces() {
        for (line, expected) in [
            (r"x\ ", "x "),
            (r"x\\ ", r"x\"),
            (r"x\\\ ", r"x\ "),
            (r"x\\\\ ", r"x\\"),
            (r"x\\\ y", r"x\ y"),
        ] {
            let rule = parse_line(line, Path::new("")).unwrap();
            for name in ["x ", r"x\", r"x\ ", r"x\\", r"x\\ ", r"x\ y"] {
                assert_eq!(
                    rule.pattern.matches(name),
                    name == expected,
                    "{line:?} {name:?}"
                );
            }
        }
    }

    #[test]
    fn ignore_bom_empty_rules_and_escaped_literals() {
        let dir = tempfile::tempdir().unwrap();
        fs::write(
            dir.path().join(".ignore"),
            "\u{feff}*.log\n!\n/\n\\#hash\n\\!bang\nend\\  \n",
        )
        .unwrap();
        let rules = GitignoreRules::load_for_root(dir.path());
        assert_eq!(rules.rules.len(), 4);
        for name in ["foo.log", "#hash", "!bang", "end "] {
            assert!(rules.is_ignored(Path::new(name), false), "{name:?}");
        }
        assert!(!rules.is_ignored(Path::new("end"), false));
    }
}
