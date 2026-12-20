use clap::Parser;
use glob::Pattern;
use rstest::rstest;
use rust_tree::rust_tree::cli::run_with_args;
use rust_tree::rust_tree::cli::{cli_to_options, Cli};
use rust_tree::rust_tree::options::TreeOptions;
use std::fs;
use tempfile::TempDir;

fn create_test_options() -> TreeOptions {
    let cli = Cli::try_parse_from([
        "tree",
        "-L",
        "2",
        "-f",
        "-s",
        "-P",
        "*.rs",
        "-I",
        "target",
        "-n",
        "-A",
        "-r",
        "-o",
        "output.txt",
        "--filelimit",
        "100",
        "--dirsfirst",
        "--noreport",
    ])
    .unwrap();
    cli_to_options(&cli).unwrap()
}

#[test]
fn test_tree_options_construction() {
    let options = create_test_options();

    // Test all fields are set correctly
    assert!(!options.all_files);
    assert_eq!(options.level, Some(2));
    assert!(options.full_path);
    assert!(!options.dir_only);
    assert!(!options.no_indent);
    assert!(options.print_size);
    assert!(!options.human_readable);
    assert!(options.pattern_glob.is_some());
    assert!(!options.exclude_patterns.is_empty());
    assert!(!options.color);
    assert!(options.no_color);
    assert!(options.ascii);
    assert!(!options.sort_by_time);
    assert!(options.reverse);
    assert!(!options.print_mod_date);
    assert_eq!(options.output_file, Some("output.txt".to_string()));
    assert_eq!(options.file_limit, Some(100));
    assert!(options.dirs_first);
    assert!(!options.classify);
    assert!(options.no_report);
    assert!(!options.print_permissions);
    assert!(!options.from_file);
}

#[test]
fn test_tree_options_defaults() {
    let options = cli_to_options(&Cli::try_parse_from(["tree"]).unwrap()).unwrap();

    // Test default values
    assert!(!options.all_files);
    assert_eq!(options.level, None);
    assert!(!options.full_path);
    assert!(options.pattern_glob.is_none());
    assert!(options.exclude_patterns.is_empty());
    assert_eq!(options.output_file, None);
    assert_eq!(options.file_limit, None);
}

#[test]
fn test_pattern_creation() {
    // Test valid glob patterns
    let pattern1 = Pattern::new("*.rs").unwrap();
    assert!(pattern1.matches("main.rs"));
    assert!(!pattern1.matches("main.txt"));

    let pattern2 = Pattern::new("test*").unwrap();
    assert!(pattern2.matches("test_file.rs"));
    assert!(pattern2.matches("tests"));
    assert!(!pattern2.matches("main.rs"));

    let pattern3 = Pattern::new("*.*").unwrap();
    assert!(pattern3.matches("main.rs"));
    assert!(pattern3.matches("Cargo.toml"));
    assert!(!pattern3.matches("README"));
}

#[test]
fn test_invalid_patterns() {
    // Test invalid glob patterns should fail
    assert!(Pattern::new("[").is_err());
    assert!(Pattern::new("**[**").is_err());
}

#[test]
fn test_conflicting_options() {
    let cli = Cli::try_parse_from(["tree", "-C", "-n", "-s", "-H", "-d", "-P", "*.rs"]).unwrap();
    let opts = cli_to_options(&cli).unwrap();
    assert!(opts.color && opts.no_color && opts.print_size && opts.human_readable && opts.dir_only);
    assert!(opts.pattern_glob.unwrap().matches("lib.rs"));
}

#[test]
fn invalid_patterns_name_the_flag() {
    for flag in ["-P", "-I"] {
        let cli = Cli::try_parse_from(["tree", flag, "["]).unwrap();
        assert_eq!(
            cli_to_options(&cli).err().unwrap(),
            Pattern::new("[").unwrap_err().to_string()
        );
        let args = ["tree", flag, "["].map(String::from).to_vec();
        let error = run_with_args(args).unwrap_err().to_string();
        assert!(error.contains(flag) && error.contains('['));
    }
}

fn make_test_dir() -> TempDir {
    let dir = TempDir::new().unwrap();
    fs::write(dir.path().join("hello.txt"), "hello").unwrap();
    fs::create_dir(dir.path().join("subdir")).unwrap();
    fs::write(dir.path().join("subdir").join("nested.rs"), "fn main(){}").unwrap();
    dir
}

#[rstest]
#[case::basic(&[])]
#[case::all_files(&["-a"])]
#[case::dirs_only(&["-d"])]
#[case::noreport(&["--noreport"])]
#[case::level_limit(&["-L", "1"])]
#[case::ascii(&["-A"])]
#[case::classify(&["-F"])]
#[case::full_path(&["-f"])]
#[case::no_indent(&["-i"])]
#[case::size(&["-s"])]
#[case::reverse(&["-r"])]
fn test_run_with_args_success(#[case] extra_flags: &[&str]) {
    let dir = make_test_dir();
    let mut args: Vec<String> = vec!["tree".to_string(), dir.path().to_str().unwrap().to_string()];
    args.extend(extra_flags.iter().map(|f| f.to_string()));
    let result = run_with_args(args);
    assert!(
        result.is_ok(),
        "run_with_args failed with flags {extra_flags:?}: {result:?}"
    );
}
