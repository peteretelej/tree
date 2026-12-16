use glob::{MatchOptions, Pattern};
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

fn parse_line(line: &str, source_dir: &Path) -> Option<GitignoreRule> {
    let mut trimmed = line;
    while let Some(before) = trimmed.strip_suffix(' ') {
        if before.bytes().rev().take_while(|&b| b == b'\\').count() % 2 == 1 {
            break;
        }
        trimmed = before;
    }
    if trimmed.is_empty() || trimmed.starts_with('#') {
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
    let mut s = s.replace(r"\ ", " ");

    let anchored = has_leading_slash || s.contains('/');

    if !anchored {
        s = format!("**/{s}");
    }

    let pattern = Pattern::new(&s).ok()?;

    Some(GitignoreRule {
        pattern,
        negated,
        dir_only,
        source_dir: source_dir.to_path_buf(),
    })
}

fn load_ignore_file(path: &Path, source_dir: &Path) -> Vec<GitignoreRule> {
    if !path.is_file() {
        return Vec::new();
    }
    let Ok(file) = fs::File::open(path) else {
        return Vec::new();
    };
    let Ok(metadata) = file.metadata() else {
        return Vec::new();
    };
    let mut content = String::new();
    // Ignore a growing file rather than parse a partial rule.
    if !metadata.is_file()
        || file
            .take(metadata.len().saturating_add(1))
            .read_to_string(&mut content)
            .is_err()
        || content.len() as u64 > metadata.len()
    {
        return Vec::new();
    }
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
            if rule.pattern.matches_path_with(match_path, MATCH_OPTIONS) {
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
