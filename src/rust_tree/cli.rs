// CLI module - handles cli flag parsing

use clap::{ArgAction, ArgMatches, Command, CommandFactory, FromArgMatches, Parser};
use glob::Pattern;
use std::io;

use crate::rust_tree::options::{ListingOptions, TreeOptions};

// Custom function to validate the glob pattern
pub fn parse_glob_pattern(s: &str) -> Result<Pattern, String> {
    Pattern::new(s).map_err(|e| e.to_string())
}

#[derive(Parser, Debug)]
#[command(
    author,
    version,
    about,
    long_about = None,
    help_template = "\
{name} {version}

{about}
Source: https://github.com/peteretelej/tree

{usage-heading} {usage}

{all-args}"
)]
pub struct Cli {
    #[arg(default_value = ".", help = "The path to the directory to list.")]
    pub path: String,

    #[arg(short = 'a', long = "all", help = "Include hidden files.")]
    pub all_files: bool,

    #[arg(
        short = 'L',
        long = "level",
        help = "Descend only level directories deep."
    )]
    pub level: Option<u32>,

    #[arg(short = 'd', long = "directories", help = "List directories only.")]
    pub dir_only: bool,

    #[arg(
        short = 'i',
        long = "no-indent",
        help = "Turn off file/directory indentation."
    )]
    pub no_indent: bool,

    #[arg(
        short = 's',
        long = "size",
        help = "Print the size of each file in bytes."
    )]
    pub print_size: bool,

    #[arg(
        short = 'H',
        long = "human-readable",
        help = "Print the size in a more human-readable format."
    )]
    pub human_readable: bool,

    #[arg(
        short = 'P',
        long = "pattern",
        help = "List only those files that match the wild-card pattern."
    )]
    pub pattern: Option<String>,

    #[arg(
        short = 'I',
        long = "exclude",
        help = "Do not list files that match the wild-card pattern. May be repeated."
    )]
    pub exclude: Vec<String>,

    #[arg(
        short = 'f',
        long = "full-path",
        help = "Prints the full path prefix for each file."
    )]
    pub full_path: bool,

    #[arg(
        short = 'C',
        long = "color",
        help = "Use built-in colors even when piping output."
    )]
    pub color: bool,

    #[arg(
        short = 'n',
        long = "no-color",
        help = "Turn colorization off always (--no-color overrides --color)."
    )]
    pub no_color: bool,

    #[arg(
        short = 'A',
        long = "ascii",
        help = "Use ASCII characters for the indentation lines instead of Unicode box drawing."
    )]
    pub ascii: bool,

    #[arg(
        short = 't',
        long = "sort-by-time",
        help = "Sort output by last modification time instead of alphabetically."
    )]
    pub sort_by_time: bool,

    #[arg(short = 'r', long = "reverse", help = "Reverse the sort order.")]
    pub reverse: bool,

    #[arg(
        short = 'D',
        long = "mod-date",
        help = "Print the date of last modification."
    )]
    pub print_mod_date: bool,

    #[arg(short = 'o', long = "output", help = "Send output to filename.")]
    pub output_file: Option<String>,

    #[arg(
        long = "filelimit",
        value_name = "#",
        help = "Do not descend directories that contain more than # entries."
    )]
    pub file_limit: Option<u64>,

    #[arg(long = "dirsfirst", help = "List directories before files.")]
    pub dirs_first: bool,

    #[arg(
        short = 'F',
        long = "classify",
        help = "Append indicator (one of */=@|%>) to entries."
    )]
    pub classify: bool,

    #[arg(
        long = "noreport",
        help = "Omits printing of the file and directory report at the end of the tree listing."
    )]
    pub no_report: bool,

    #[arg(short = 'p', help = "Print the protections for each file (unix only).")]
    pub print_permissions: bool,

    #[arg(long = "fromfile", help = "Read listing from file/stdin")]
    pub fromfile: bool,

    #[arg(
        long = "icons",
        help = "Show icons for files and directories based on their type and extension."
    )]
    pub icons: bool,

    #[arg(
        long = "prune",
        help = "Prune directories with no matching files when using -P or -I. Has increased memory usage."
    )]
    pub prune: bool,

    #[arg(
        long = "matchdirs",
        help = "Match directory names with -P. Include files directly inside matching directories."
    )]
    pub match_dirs: bool,
}

fn parse_patterns(
    values: impl IntoIterator<Item = impl AsRef<str>>,
    flag: &str,
) -> Result<Vec<Pattern>, String> {
    let parse = |part: &str| parse_glob_pattern(part).map_err(|e| format!("{flag}: {part:?}: {e}"));
    let mut patterns = Vec::new();
    for value in values {
        let value = value.as_ref();
        if value.is_empty() {
            patterns.push(parse("")?);
            continue;
        }
        let mut start = 0;
        let mut chars = value.char_indices().peekable();
        while let Some((index, ch)) = chars.next() {
            if ch == '[' {
                // A leading ] is literal, including after the optional negation.
                chars.next_if(|&(_, c)| c == '!');
                chars.next_if(|&(_, c)| c == ']');
                chars.find(|&(_, c)| c == ']');
            } else if ch == '|' {
                if start < index {
                    patterns.push(parse(&value[start..index])?);
                }
                start = index + 1;
            }
        }
        if start < value.len() {
            patterns.push(parse(&value[start..])?);
        }
    }
    Ok(patterns)
}

/// Convert the single-pattern library interface. Each string is one glob.
pub fn cli_to_options(cli: &Cli) -> Result<TreeOptions, String> {
    let pattern = cli.pattern.as_deref().map(parse_glob_pattern).transpose()?;
    let excludes = cli
        .exclude
        .iter()
        .map(|p| parse_glob_pattern(p))
        .collect::<Result<_, _>>()?;
    Ok(options_with_patterns(cli, pattern, excludes))
}

fn options_with_patterns(
    cli: &Cli,
    pattern_glob: Option<Pattern>,
    exclude_patterns: Vec<Pattern>,
) -> TreeOptions {
    TreeOptions {
        all_files: cli.all_files,
        level: cli.level,
        full_path: cli.full_path,
        dir_only: cli.dir_only,
        no_indent: cli.no_indent,
        print_size: cli.print_size,
        human_readable: cli.human_readable,
        pattern_glob,
        match_dirs: cli.match_dirs,
        exclude_patterns,
        color: cli.color,
        no_color: cli.no_color,
        ascii: cli.ascii,
        sort_by_time: cli.sort_by_time,
        reverse: cli.reverse,
        print_mod_date: cli.print_mod_date,
        output_file: cli.output_file.clone(),
        file_limit: cli.file_limit,
        dirs_first: cli.dirs_first,
        classify: cli.classify,
        no_report: cli.no_report,
        print_permissions: cli.print_permissions,
        from_file: cli.fromfile,
        icons: cli.icons,
        prune: cli.prune,
    }
}

#[derive(Parser)]
struct Invocation {
    #[command(flatten)]
    cli: Cli,

    #[arg(long, help = "Exclude entries matching .gitignore rules.")]
    gitignore: bool,

    #[arg(long, help = "Underline names matching -P unless --no-color is set.")]
    highlight: bool,
}

impl Invocation {
    fn executable_command() -> Command {
        Self::command()
            .args_override_self(true)
            .mut_args(|arg| match arg.get_id().as_str() {
                "pattern" => arg.action(ArgAction::Append),
                "level" => arg.value_parser(clap::value_parser!(u32).range(1..)),
                _ => arg,
            })
    }

    fn run(mut matches: ArgMatches) -> io::Result<()> {
        // Extract every -P before Cli's single-value field consumes the matches.
        let patterns = matches
            .remove_many::<String>("pattern")
            .into_iter()
            .flatten();
        let invocation = Self::from_arg_matches_mut(&mut matches)
            .map_err(|e| io::Error::new(io::ErrorKind::InvalidInput, e))?;
        let invalid_pattern =
            |e| io::Error::new(io::ErrorKind::InvalidInput, format!("Invalid pattern: {e}"));
        let includes = parse_patterns(patterns, "-P").map_err(invalid_pattern)?;
        let excludes = parse_patterns(&invocation.cli.exclude, "-I").map_err(invalid_pattern)?;
        let options = options_with_patterns(&invocation.cli, None, excludes);
        let mut listing = ListingOptions::new(&options);
        listing.additional_patterns = &includes;
        listing.gitignore = invocation.gitignore;
        listing.highlight = invocation.highlight;
        listing.list_directory(&invocation.cli.path)
    }
}

/// Main CLI execution function
pub fn run_cli() -> io::Result<()> {
    Invocation::run(Invocation::executable_command().get_matches())
}

/// Execute with provided arguments (useful for testing)
pub fn run_with_args(args: Vec<String>) -> io::Result<()> {
    let matches = Invocation::executable_command()
        .try_get_matches_from(args)
        .map_err(|e| io::Error::new(io::ErrorKind::InvalidInput, e))?;
    Invocation::run(matches)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_parse_glob_pattern_valid() {
        let result = parse_glob_pattern("*.rs");
        assert!(result.is_ok());

        let pattern = result.unwrap();
        assert!(pattern.matches("main.rs"));
        assert!(!pattern.matches("main.txt"));
    }

    #[test]
    fn test_parse_glob_pattern_invalid() {
        let result = parse_glob_pattern("[");
        assert!(result.is_err());
    }

    #[test]
    fn test_cli_to_options_default() {
        let cli = Cli {
            path: ".".to_string(),
            all_files: false,
            level: None,
            dir_only: false,
            no_indent: false,
            print_size: false,
            human_readable: false,
            pattern: None,
            exclude: vec![],
            full_path: false,
            color: false,
            no_color: false,
            ascii: false,
            sort_by_time: false,
            reverse: false,
            print_mod_date: false,
            output_file: None,
            file_limit: None,
            dirs_first: false,
            classify: false,
            no_report: false,
            print_permissions: false,
            fromfile: false,
            icons: false,
            prune: false,
            match_dirs: false,
        };

        let options = cli_to_options(&cli).unwrap();
        assert!(!options.all_files);
        assert!(options.level.is_none());
        assert!(!options.dir_only);
        assert!(options.pattern_glob.is_none());
        assert!(options.exclude_patterns.is_empty());
    }

    #[test]
    fn test_cli_to_options_with_patterns() {
        let cli = Cli {
            path: ".".to_string(),
            all_files: true,
            level: Some(2),
            dir_only: false,
            no_indent: false,
            print_size: true,
            human_readable: true,
            pattern: Some("*.rs".to_string()),
            exclude: vec!["target".to_string()],
            full_path: true,
            color: true,
            no_color: false,
            ascii: true,
            sort_by_time: true,
            reverse: true,
            print_mod_date: true,
            output_file: Some("output.txt".to_string()),
            file_limit: Some(100),
            dirs_first: true,
            classify: true,
            no_report: true,
            print_permissions: true,
            fromfile: true,
            icons: false,
            prune: false,
            match_dirs: false,
        };

        let options = cli_to_options(&cli).unwrap();
        assert!(options.all_files);
        assert_eq!(options.level, Some(2));
        assert!(options.print_size);
        assert!(options.human_readable);
        assert!(options.pattern_glob.is_some());
        assert!(!options.exclude_patterns.is_empty());
        assert!(options.full_path);
        assert!(options.color);
        assert!(options.ascii);
        assert!(options.sort_by_time);
        assert!(options.reverse);
        assert!(options.print_mod_date);
        assert_eq!(options.output_file, Some("output.txt".to_string()));
        assert_eq!(options.file_limit, Some(100));
        assert!(options.dirs_first);
        assert!(options.classify);
        assert!(options.no_report);
        assert!(options.print_permissions);
        assert!(options.from_file);
    }
    #[test]
    fn library_conversion_preserves_literal_pipes() {
        let cli = Cli::try_parse_from(["tree", "-P", "a|b", "-I", "src|docs"]).unwrap();
        let options = cli_to_options(&cli).unwrap();
        assert_eq!(options.pattern_glob.unwrap().as_str(), "a|b");
        assert_eq!(options.exclude_patterns.len(), 1);
        assert_eq!(options.exclude_patterns[0].as_str(), "src|docs");
        let excludes = parse_patterns(&cli.exclude, "-I").unwrap();
        assert_eq!(excludes.len(), 2);
        assert!(excludes[0].matches("src"));
        assert!(excludes[1].matches("docs"));
    }

    #[test]
    fn test_cli_to_options_invalid_pattern() {
        let cli = Cli {
            path: ".".to_string(),
            all_files: false,
            level: None,
            dir_only: false,
            no_indent: false,
            print_size: false,
            human_readable: false,
            pattern: Some("[".to_string()), // Invalid pattern
            exclude: vec![],
            full_path: false,
            color: false,
            no_color: false,
            ascii: false,
            sort_by_time: false,
            reverse: false,
            print_mod_date: false,
            output_file: None,
            file_limit: None,
            dirs_first: false,
            classify: false,
            no_report: false,
            print_permissions: false,
            fromfile: false,
            icons: false,
            prune: false,
            match_dirs: false,
        };

        let result = cli_to_options(&cli);
        assert!(result.is_err());
    }

    #[test]
    fn test_run_with_args_basic() {
        // Test basic execution - this should work without error
        let args = vec!["tree".to_string(), "--help".to_string()];
        // This will fail because --help causes clap to exit, but we test the parsing
        let result = run_with_args(args);
        // Help flag causes early exit, so we expect an error here
        assert!(result.is_err());
    }

    #[test]
    fn test_run_with_args_invalid() {
        let args = vec!["tree".to_string(), "--invalid-flag".to_string()];
        let result = run_with_args(args);
        assert!(result.is_err());
    }

    #[test]
    fn literal_closing_bracket_keeps_pipes_inside_classes() {
        for (value, negated) in [("[]|]*|*.rs", false), ("[!]|]*|*.rs", true)] {
            for flag in ["-P", "-I"] {
                let patterns = parse_patterns([value], flag).unwrap();
                assert_eq!(patterns.len(), 2);
                assert_eq!(patterns[0].matches("]x"), !negated);
                assert_eq!(patterns[0].matches("|x"), !negated);
                assert_eq!(patterns[0].matches("other"), negated);
                assert!(patterns[1].matches("lib.rs"));
            }
        }
    }

    #[test]
    fn preserve_literal_spaces_pipes_and_empty_patterns() {
        let patterns = parse_patterns(["| leading|[a|b]*||end |", ""], "-P").unwrap();
        assert_eq!(patterns.len(), 4);
        assert!(patterns[0].matches(" leading"));
        assert!(patterns[1].matches("|name"));
        assert!(patterns[2].matches("end "));
        assert!(!patterns[3].matches("name"));
    }

    #[test]
    fn executable_overrides_valid_options_only() {
        let matches = Invocation::executable_command()
            .try_get_matches_from(["tree", "--filelimit=1", "--filelimit", "3"])
            .unwrap();
        assert_eq!(matches.get_one::<u64>("file_limit"), Some(&3));
        assert!(Invocation::executable_command()
            .try_get_matches_from(["tree", "-L", "0", "-L", "2"])
            .is_err());
    }

    #[test]
    fn executable_and_library_grammars() {
        let depth = ["tree", "-L", "0"];
        assert_eq!(Cli::try_parse_from(depth).unwrap().level, Some(0));
        assert!(Invocation::executable_command()
            .try_get_matches_from(depth)
            .is_err());
        for args in [
            &["tree", "-L", "1", "-L", "3"][..],
            &["tree", "-P", "a", "-P", "b"][..],
            &["tree", "--gitignore"],
            &["tree", "--highlight"],
        ] {
            assert!(Cli::try_parse_from(args).is_err());
            assert!(Invocation::executable_command()
                .try_get_matches_from(args)
                .is_ok());
        }
    }
}
