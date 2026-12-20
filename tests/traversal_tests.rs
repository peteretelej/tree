use glob::Pattern;
use rstest::rstest;
use rust_tree::rust_tree::options::TreeOptions;
use rust_tree::rust_tree::traversal::{list_directory, list_directory_as_string};
use std::fs;
use std::io::Write;
use std::path::PathBuf;
use tempfile::{tempdir, NamedTempFile};

fn list_with_ignore(
    path: impl AsRef<std::path::Path>,
    options: &TreeOptions,
) -> std::io::Result<String> {
    let mut listing = rust_tree::rust_tree::options::ListingOptions::new(options);
    listing.gitignore = true;
    listing.list_directory_as_string(path)
}

// Helper function to create a temporary directory structure for testing
fn create_test_directory() -> tempfile::TempDir {
    let temp_dir = tempdir().unwrap();
    let temp_path = temp_dir.path();

    // Create directory structure
    fs::create_dir(temp_path.join("src")).unwrap();
    fs::create_dir(temp_path.join("tests")).unwrap();
    fs::create_dir(temp_path.join(".hidden")).unwrap();

    // Create files
    fs::write(temp_path.join("README.md"), "# Test Project").unwrap();
    fs::write(temp_path.join("Cargo.toml"), "[package]").unwrap();
    fs::write(temp_path.join("src").join("main.rs"), "fn main() {}").unwrap();
    fs::write(temp_path.join("src").join("lib.rs"), "// lib").unwrap();
    fs::write(temp_path.join("tests").join("test.rs"), "#[test]").unwrap();
    fs::write(temp_path.join(".hidden").join("secret.txt"), "secret").unwrap();
    fs::write(temp_path.join(".gitignore"), "target/").unwrap();

    temp_dir
}

// Helper function to create default TreeOptions
fn create_default_options() -> TreeOptions {
    TreeOptions {
        all_files: false,
        level: None,
        full_path: false,
        dir_only: false,
        no_indent: false,
        print_size: false,
        human_readable: false,
        pattern_glob: None,
        exclude_patterns: vec![],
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
        from_file: false,
        icons: false,
        prune: false,
        match_dirs: false,
    }
}

#[test]
fn subtree_call_preserves_caller_limits_indentation_and_counters() {
    use rust_tree::rust_tree::{icons::IconManager, traversal::traverse_directory};

    let root = tempdir().unwrap();
    let selected = root.path().join("selected");
    fs::create_dir_all(selected.join("child")).unwrap();
    fs::write(selected.join("child/hidden-by-limit"), "").unwrap();
    fs::write(selected.join("other.txt"), "").unwrap();
    let options = TreeOptions {
        ascii: true,
        level: Some(1),
        file_limit: Some(0),
        pattern_glob: Some(Pattern::new("selected").unwrap()),
        match_dirs: true,
        ..Default::default()
    };
    let mut bytes = Vec::new();
    let mut stats = (7, 11);
    assert!(traverse_directory(
        &mut bytes,
        root.path(),
        &selected,
        &options,
        1,
        &mut stats,
        &[false, true],
        &IconManager::new()
    )
    .unwrap());
    assert_eq!(stats, (8, 12));
    assert_eq!(bytes, b"|       |-- child\n|       `-- other.txt\n");
}

#[test]
fn failed_write_preserves_the_count_before_a_pruned_subtree() {
    use rust_tree::rust_tree::{icons::IconManager, traversal::traverse_directory};

    let root = tempdir().unwrap();
    fs::create_dir(root.path().join("nested")).unwrap();
    fs::write(root.path().join("a.rs"), "").unwrap();
    fs::write(root.path().join("nested/b.rs"), "").unwrap();
    let options = TreeOptions {
        no_indent: true,
        pattern_glob: Some(Pattern::new("*.rs").unwrap()),
        prune: true,
        ..Default::default()
    };
    let mut bytes = [0; 14];
    let mut stats = (7, 11);
    let error = traverse_directory(
        &mut bytes.as_mut_slice(),
        root.path(),
        root.path(),
        &options,
        0,
        &mut stats,
        &[],
        &IconManager::new(),
    )
    .unwrap_err();
    assert_eq!(error.kind(), std::io::ErrorKind::WriteZero);
    assert_eq!(&bytes, b"a.rs\nnested\nb.");
    assert_eq!(stats, (7, 12));
}

#[test]
fn additional_patterns_extend_the_base_pattern_in_both_renderers() {
    let root = tempdir().unwrap();
    let names = ["a.rs", "b.md", "hidden.txt"];
    for name in names {
        fs::write(root.path().join(name), "").unwrap();
    }
    let mut input = NamedTempFile::new().unwrap();
    writeln!(input, "{}", names.join("\n")).unwrap();
    let extra = [Pattern::new("*.md").unwrap()];
    for (path, from_file) in [(root.path(), false), (input.path(), true)] {
        let base = TreeOptions {
            from_file,
            pattern_glob: Some(Pattern::new("*.rs").unwrap()),
            ..Default::default()
        };
        let mut listing = rust_tree::ListingOptions::new(&base);
        listing.additional_patterns = &extra;
        listing.highlight = true;
        let text = listing.list_directory_as_string(path).unwrap();
        assert!(text.contains("\x1b[4ma.rs\x1b[0m"));
        assert!(text.contains("\x1b[4mb.md\x1b[0m"));
        assert!(!text.contains("hidden.txt"));
    }
}

#[test]
fn test_list_directory_basic() {
    let temp_dir = create_test_directory();
    let options = create_default_options();

    // Test that basic directory listing works without error
    let result = list_directory(temp_dir.path(), &options);
    assert!(result.is_ok());
}

#[test]
fn test_list_directory_with_all_files() {
    let temp_dir = create_test_directory();
    let mut options = create_default_options();
    options.all_files = true;

    // Test that all_files option works without error
    let result = list_directory(temp_dir.path(), &options);
    assert!(result.is_ok());
}

#[test]
fn test_list_directory_with_pattern() {
    let temp_dir = create_test_directory();
    let mut options = create_default_options();
    options.pattern_glob = Some(Pattern::new("*.rs").unwrap());

    // Test that pattern filtering works without error
    let result = list_directory(temp_dir.path(), &options);
    assert!(result.is_ok());
}

#[test]
fn test_list_directory_exclude_pattern() {
    let temp_dir = create_test_directory();
    let mut options = create_default_options();
    options.exclude_patterns = vec![Pattern::new("target").unwrap()];

    // Test that exclude pattern works without error
    let result = list_directory(temp_dir.path(), &options);
    assert!(result.is_ok());
}

#[test]
fn test_list_directory_dirs_only() {
    let temp_dir = create_test_directory();
    let mut options = create_default_options();
    options.dir_only = true;

    // Test that directories-only mode works without error
    let result = list_directory(temp_dir.path(), &options);
    assert!(result.is_ok());
}

#[test]
fn test_list_directory_with_depth_limit() {
    let temp_dir = create_test_directory();
    let mut options = create_default_options();
    options.level = Some(1);

    // Test that depth limiting works without error
    let result = list_directory(temp_dir.path(), &options);
    assert!(result.is_ok());
}

#[test]
fn test_list_directory_with_sizes() {
    let temp_dir = create_test_directory();
    let mut options = create_default_options();
    options.print_size = true;

    // Test that size printing works without error
    let result = list_directory(temp_dir.path(), &options);
    assert!(result.is_ok());
}

#[test]
fn test_list_directory_human_readable_sizes() {
    let temp_dir = create_test_directory();
    let mut options = create_default_options();
    options.print_size = true;
    options.human_readable = true;

    // Test that human-readable sizes work without error
    let result = list_directory(temp_dir.path(), &options);
    assert!(result.is_ok());
}

#[test]
fn test_list_directory_with_modification_dates() {
    let temp_dir = create_test_directory();
    let mut options = create_default_options();
    options.print_mod_date = true;

    // Test that modification date printing works without error
    let result = list_directory(temp_dir.path(), &options);
    assert!(result.is_ok());
}

#[test]
fn test_list_directory_sort_by_time() {
    let temp_dir = create_test_directory();
    let mut options = create_default_options();
    options.sort_by_time = true;

    let old = temp_dir.path().join("README.md");
    fs::File::options()
        .write(true)
        .open(old)
        .unwrap()
        .set_modified(std::time::UNIX_EPOCH)
        .unwrap();
    let output = list_directory_as_string(temp_dir.path(), &options).unwrap();
    assert!(output.find("README.md").unwrap() < output.find("Cargo.toml").unwrap());
}

#[test]
fn test_list_directory_reverse_sort() {
    let temp_dir = create_test_directory();
    let mut options = create_default_options();
    options.reverse = true;

    // Test that reverse sorting works without error
    let result = list_directory(temp_dir.path(), &options);
    assert!(result.is_ok());
}

#[test]
fn test_list_directory_dirs_first() {
    let temp_dir = create_test_directory();
    let mut options = create_default_options();
    options.dirs_first = true;

    // Test that directories-first sorting works without error
    let result = list_directory(temp_dir.path(), &options);
    assert!(result.is_ok());
}

#[test]
fn test_list_directory_ascii_mode() {
    let temp_dir = create_test_directory();
    let mut options = create_default_options();
    options.ascii = true;

    // Test that ASCII mode works without error
    let result = list_directory(temp_dir.path(), &options);
    assert!(result.is_ok());
}

#[test]
fn test_list_directory_full_path() {
    let temp_dir = create_test_directory();
    let mut options = create_default_options();
    options.full_path = true;

    // Test that full path mode works without error
    let result = list_directory(temp_dir.path(), &options);
    assert!(result.is_ok());
}

#[test]
fn test_list_directory_no_indent() {
    let temp_dir = create_test_directory();
    let mut options = create_default_options();
    options.no_indent = true;

    // Test that no-indent mode works without error
    let result = list_directory(temp_dir.path(), &options);
    assert!(result.is_ok());
}

#[test]
fn test_list_directory_classify() {
    let temp_dir = create_test_directory();
    let mut options = create_default_options();
    options.classify = true;

    // Test that classify mode works without error
    let result = list_directory(temp_dir.path(), &options);
    assert!(result.is_ok());
}

#[test]
fn test_list_directory_no_report() {
    let temp_dir = create_test_directory();
    let mut options = create_default_options();
    options.no_report = true;

    // Test that no-report mode works without error
    let result = list_directory(temp_dir.path(), &options);
    assert!(result.is_ok());
}

#[cfg(unix)]
#[test]
fn test_list_directory_with_permissions() {
    let temp_dir = create_test_directory();
    let mut options = create_default_options();
    options.print_permissions = true;

    // Test that permission printing works without error
    let result = list_directory(temp_dir.path(), &options);
    assert!(result.is_ok());
}

/// A symlink to a directory must draw the directory icon. `entry.metadata()`
/// does not traverse symlinks, so deriving the type from it reports the entry
/// as neither file nor dir and silently falls through to the file icon.
#[cfg(unix)]
#[test]
fn test_icons_follow_symlink_to_directory() {
    let temp_dir = tempdir().unwrap();
    let root = temp_dir.path();
    fs::create_dir(root.join("realdir")).unwrap();
    std::os::unix::fs::symlink(root.join("realdir"), root.join("linkdir")).unwrap();

    let mut options = create_default_options();
    options.icons = true;

    let output = list_directory_as_string(root, &options).unwrap();
    let link_line = output
        .lines()
        .find(|l| l.contains("linkdir"))
        .unwrap_or_else(|| panic!("no line for linkdir in:\n{output}"));

    assert!(
        link_line.contains('\u{1F4C1}'),
        "symlink to a directory should use the directory icon, got {link_line:?}"
    );
}

#[test]
fn test_list_directory_with_file_limit() {
    let temp_dir = create_test_directory();
    let mut options = create_default_options();
    options.file_limit = Some(1);
    let output = list_directory_as_string(temp_dir.path(), &options).unwrap();
    assert!(output.contains("test.rs"));
    assert!(!output.contains("main.rs"));
    options.file_limit = Some(2);
    assert!(list_directory_as_string(temp_dir.path(), &options)
        .unwrap()
        .contains("main.rs"));
}

#[test]
fn test_output_capture() {
    let temp_dir = create_test_directory();
    let options = create_default_options();

    // Test that directory listing works (output goes to stdout)
    let result = list_directory(temp_dir.path(), &options);
    assert!(result.is_ok());
}

#[test]
fn test_traverse_directory_with_output_file() {
    let temp_dir = create_test_directory();
    let mut temp_file = NamedTempFile::new().unwrap();
    let mut options = create_default_options();
    options.output_file = Some(temp_file.path().to_string_lossy().to_string());

    // Test that output file option works
    let result = list_directory(temp_dir.path(), &options);
    assert!(result.is_ok());

    // File should have been written to
    temp_file.flush().unwrap();
    let file_size = temp_file.as_file().metadata().unwrap().len();
    assert!(file_size > 0);
}

#[test]
fn test_list_directory_nonexistent_path() {
    let options = create_default_options();
    let temp = tempdir().unwrap();
    let err = list_directory(temp.path().join("missing"), &options).unwrap_err();
    assert_eq!(err.kind(), std::io::ErrorKind::NotFound);
}

#[test]
fn test_list_directory_combined_options() {
    let temp_dir = create_test_directory();
    let mut options = create_default_options();

    // Test multiple options combined
    options.all_files = true;
    options.print_size = true;
    options.human_readable = true;
    options.print_mod_date = true;
    options.sort_by_time = true;
    options.dirs_first = true;
    options.level = Some(2);

    let result = list_directory(temp_dir.path(), &options);
    assert!(result.is_ok());
}

#[test]
fn test_multiple_pattern_combinations() {
    let temp_dir = create_test_directory();

    // Test different pattern combinations
    let patterns = vec![
        "*.rs", "*.md", "Cargo.*", "*test*", ".*", // hidden files
    ];

    for pattern_str in patterns {
        let mut options = create_default_options();
        options.pattern_glob = Some(Pattern::new(pattern_str).unwrap());
        options.all_files = true; // Include hidden files for .* pattern

        let result = list_directory(temp_dir.path(), &options);
        assert!(result.is_ok(), "Failed with pattern: {}", pattern_str);
    }
}

#[test]
fn test_exclude_pattern_combinations() {
    let temp_dir = create_test_directory();

    // Test different exclude patterns
    let exclude_patterns = vec![
        "*.md", "test*", ".*", // exclude hidden files
        "src",
    ];

    for pattern_str in exclude_patterns {
        let mut options = create_default_options();
        options.exclude_patterns = vec![Pattern::new(pattern_str).unwrap()];
        options.all_files = true;

        let result = list_directory(temp_dir.path(), &options);
        assert!(
            result.is_ok(),
            "Failed with exclude pattern: {}",
            pattern_str
        );
    }
}

#[test]
fn test_depth_level_variations() {
    let temp_dir = create_test_directory();

    // Test different depth levels
    for level in 0..=5 {
        let mut options = create_default_options();
        options.level = Some(level);

        let result = list_directory(temp_dir.path(), &options);
        assert!(result.is_ok(), "Failed with depth level: {}", level);
    }
}

#[test]
fn test_file_limit_variations() {
    let temp_dir = create_test_directory();

    // Test different file limits
    for limit in 1..=10 {
        let mut options = create_default_options();
        options.file_limit = Some(limit);

        let result = list_directory(temp_dir.path(), &options);
        assert!(result.is_ok(), "Failed with file limit: {}", limit);
    }
}

#[test]
fn test_color_combinations() {
    let temp_dir = create_test_directory();

    // Test color options
    let color_configs = vec![
        (false, false), // no color flags
        (true, false),  // color enabled
        (false, true),  // no_color enabled
        (true, true),   // both (no_color should override)
    ];

    for (color, no_color) in color_configs {
        let mut options = create_default_options();
        options.color = color;
        options.no_color = no_color;

        let result = list_directory(temp_dir.path(), &options);
        assert!(
            result.is_ok(),
            "Failed with color: {}, no_color: {}",
            color,
            no_color
        );
    }
}

#[test]
fn test_empty_directory() {
    let temp_dir = tempdir().unwrap();
    // Don't create any files - test empty directory

    let options = create_default_options();
    let result = list_directory(temp_dir.path(), &options);
    assert!(result.is_ok());
}

#[test]
fn test_single_file_directory() {
    let temp_dir = tempdir().unwrap();
    fs::write(temp_dir.path().join("single.txt"), "content").unwrap();

    let options = create_default_options();
    let result = list_directory(temp_dir.path(), &options);
    assert!(result.is_ok());
}

#[test]
fn test_deeply_nested_directory() {
    let temp_dir = tempdir().unwrap();
    let mut current_path = temp_dir.path().to_path_buf();

    // Create deeply nested structure
    for i in 0..5 {
        current_path.push(format!("level_{}", i));
        fs::create_dir(&current_path).unwrap();
    }
    fs::write(current_path.join("deep_file.txt"), "deep content").unwrap();

    let options = create_default_options();
    let result = list_directory(temp_dir.path(), &options);
    assert!(result.is_ok());
}

#[test]
fn test_large_directory() {
    let temp_dir = tempdir().unwrap();

    // Create many files to test performance
    for i in 0..50 {
        fs::write(
            temp_dir.path().join(format!("file_{:03}.txt", i)),
            "content",
        )
        .unwrap();
    }

    let options = create_default_options();
    let result = list_directory(temp_dir.path(), &options);
    assert!(result.is_ok());
}

#[test]
fn test_special_characters_in_filenames() {
    let temp_dir = tempdir().unwrap();

    // Test files with special characters
    let special_files = vec![
        "file with spaces.txt",
        "file-with-dashes.txt",
        "file_with_underscores.txt",
        "file.with.dots.txt",
        "file(with)parentheses.txt",
        "file[with]brackets.txt",
    ];

    for filename in &special_files {
        fs::write(temp_dir.path().join(filename), "content").unwrap();
    }

    let options = create_default_options();
    let result = list_directory(temp_dir.path(), &options);
    assert!(result.is_ok());
}

#[test]
fn test_list_directory_as_string_basic() {
    let temp_dir = create_test_directory();
    let options = create_default_options();

    let result = list_directory_as_string(temp_dir.path(), &options);
    assert!(result.is_ok());

    let output = result.unwrap();
    assert!(!output.is_empty());

    // Check that the output contains expected directories
    assert!(output.contains("src"));
    assert!(output.contains("tests"));
    assert!(output.contains("README.md"));
    assert!(output.contains("Cargo.toml"));

    // Hidden files should not be included by default
    assert!(!output.contains(".hidden"));
    assert!(!output.contains(".gitignore"));
}

#[test]
fn test_list_directory_as_string_with_all_files() {
    let temp_dir = create_test_directory();
    let mut options = create_default_options();
    options.all_files = true;

    let result = list_directory_as_string(temp_dir.path(), &options);
    assert!(result.is_ok());

    let output = result.unwrap();

    // Hidden files should now be included
    assert!(output.contains(".hidden"));
    assert!(output.contains(".gitignore"));
}

#[test]
fn test_list_directory_as_string_with_tree_formatting() {
    let temp_dir = create_test_directory();
    let options = create_default_options();

    let result = list_directory_as_string(temp_dir.path(), &options);
    assert!(result.is_ok());

    let output = result.unwrap();

    // Check for tree formatting characters
    assert!(output.contains("├──") || output.contains("└──"));
    assert!(output.contains("│") || output.contains("|"));
}

#[test]
fn test_list_directory_as_string_with_no_report() {
    let temp_dir = create_test_directory();
    let mut options = create_default_options();
    options.no_report = true;

    let result = list_directory_as_string(temp_dir.path(), &options);
    assert!(result.is_ok());

    let output = result.unwrap();

    // Should not contain the summary report
    assert!(!output.contains("directories"));
    assert!(!output.contains("files"));
}

#[test]
fn test_list_directory_as_string_nonexistent_path() {
    let options = create_default_options();
    let nonexistent_path = "/this/path/does/not/exist";

    let result = list_directory_as_string(nonexistent_path, &options);
    assert!(result.is_err());
}

fn create_prune_test_directory() -> tempfile::TempDir {
    let temp_dir = tempdir().unwrap();
    let temp_path = temp_dir.path();

    fs::create_dir(temp_path.join("empty_dir")).unwrap();
    fs::create_dir(temp_path.join("has_txt")).unwrap();
    fs::create_dir(temp_path.join("has_txt").join("subdir")).unwrap();
    fs::create_dir(temp_path.join("no_txt")).unwrap();

    fs::write(temp_path.join("has_txt").join("file.txt"), "content").unwrap();
    fs::write(
        temp_path.join("has_txt").join("subdir").join("nested.txt"),
        "nested",
    )
    .unwrap();
    fs::write(temp_path.join("no_txt").join("file.rs"), "fn main() {}").unwrap();

    temp_dir
}

#[test]
fn test_prune_with_pattern() {
    let temp_dir = create_prune_test_directory();
    let mut options = create_default_options();
    options.pattern_glob = Some(Pattern::new("*.txt").unwrap());
    options.prune = true;

    let result = list_directory_as_string(temp_dir.path(), &options);
    assert!(result.is_ok());

    let output = result.unwrap();

    assert!(output.contains("has_txt"), "Should contain has_txt dir");
    assert!(output.contains("file.txt"), "Should contain file.txt");
    assert!(output.contains("subdir"), "Should contain subdir");
    assert!(output.contains("nested.txt"), "Should contain nested.txt");

    assert!(
        !output.contains("empty_dir"),
        "Should not contain empty_dir"
    );
    assert!(!output.contains("no_txt"), "Should not contain no_txt dir");
    assert!(!output.contains("file.rs"), "Should not contain file.rs");
}

#[test]
fn test_prune_with_exclude() {
    let temp_dir = create_prune_test_directory();
    let mut options = create_default_options();
    options.exclude_patterns = vec![Pattern::new("*.txt").unwrap()];
    options.prune = true;

    let result = list_directory_as_string(temp_dir.path(), &options);
    assert!(result.is_ok());

    let output = result.unwrap();

    assert!(output.contains("no_txt"), "Should contain no_txt dir");
    assert!(output.contains("file.rs"), "Should contain file.rs");

    assert!(
        !output.contains("empty_dir"),
        "Should not contain empty_dir"
    );
    assert!(
        !output.contains("has_txt"),
        "Should not contain has_txt (all content excluded)"
    );
}

#[test]
fn test_prune_without_filter_has_no_effect() {
    let temp_dir = create_prune_test_directory();
    let mut options = create_default_options();
    options.prune = true;

    let result = list_directory_as_string(temp_dir.path(), &options);
    assert!(result.is_ok());

    let output = result.unwrap();

    assert!(
        output.contains("empty_dir"),
        "Should contain empty_dir (no filter active)"
    );
    assert!(output.contains("has_txt"), "Should contain has_txt");
    assert!(output.contains("no_txt"), "Should contain no_txt");
}

#[test]
fn test_prune_nested_directories() {
    let temp_dir = tempdir().unwrap();
    let temp_path = temp_dir.path();

    fs::create_dir_all(temp_path.join("a").join("b").join("c")).unwrap();
    fs::write(
        temp_path.join("a").join("b").join("c").join("deep.txt"),
        "deep",
    )
    .unwrap();
    fs::create_dir(temp_path.join("empty")).unwrap();

    let mut options = create_default_options();
    options.pattern_glob = Some(Pattern::new("*.txt").unwrap());
    options.prune = true;

    let result = list_directory_as_string(temp_dir.path(), &options);
    assert!(result.is_ok());

    let output = result.unwrap();

    assert!(output.contains("deep.txt"), "Should contain deep.txt");
    assert!(!output.contains("empty"), "Should not contain empty dir");
}

fn create_matchdirs_test_directory() -> tempfile::TempDir {
    let temp_dir = tempdir().unwrap();
    let temp_path = temp_dir.path();

    // Create structure matching the plan's test case:
    // fzf_root/init.lua        (depth 2, parent matches at depth 1)
    // fzf_root/sub/nested.lua  (depth 3, parent doesn't match at depth 1)
    // project/fzf/plugin.lua   (depth 3, fzf matches but at depth 2)
    fs::create_dir_all(temp_path.join("fzf_root").join("sub").join("deep")).unwrap();
    fs::create_dir_all(temp_path.join("project").join("fzf").join("sub")).unwrap();

    fs::write(temp_path.join("fzf_root").join("init.lua"), "x").unwrap();
    fs::write(
        temp_path.join("fzf_root").join("sub").join("nested.lua"),
        "x",
    )
    .unwrap();
    fs::write(
        temp_path
            .join("fzf_root")
            .join("sub")
            .join("deep")
            .join("verydeep.lua"),
        "x",
    )
    .unwrap();
    fs::write(
        temp_path.join("project").join("fzf").join("plugin.lua"),
        "x",
    )
    .unwrap();
    fs::write(
        temp_path
            .join("project")
            .join("fzf")
            .join("sub")
            .join("nested.lua"),
        "x",
    )
    .unwrap();

    temp_dir
}

#[test]
fn test_matchdirs_depth1_contents_shown() {
    let temp_dir = create_matchdirs_test_directory();
    let mut options = create_default_options();
    options.pattern_glob = Some(Pattern::new("fzf*").unwrap());
    options.match_dirs = true;

    let result = list_directory_as_string(temp_dir.path(), &options);
    assert!(result.is_ok());

    let output = result.unwrap();

    // fzf_root matches pattern at depth 1, so its immediate children should be shown
    assert!(output.contains("fzf_root"), "Should contain fzf_root");
    assert!(
        output.contains("init.lua"),
        "Should contain init.lua (depth 2, parent matches at depth 1)"
    );
}

#[test]
fn test_matchdirs_depth2_contents_not_shown() {
    let temp_dir = create_matchdirs_test_directory();
    let mut options = create_default_options();
    options.pattern_glob = Some(Pattern::new("fzf*").unwrap());
    options.match_dirs = true;

    let result = list_directory_as_string(temp_dir.path(), &options);
    assert!(result.is_ok());

    let output = result.unwrap();

    // fzf_root/sub/nested.lua - parent "sub" doesn't match, so hidden
    assert!(
        !output.contains("nested.lua"),
        "Should not contain nested.lua (parent sub doesn't match)"
    );
    assert!(
        !output.contains("verydeep.lua"),
        "Should not contain verydeep.lua (too deep)"
    );
    // project/fzf/plugin.lua - parent "fzf" matches fzf*, so shown
    assert!(
        output.contains("plugin.lua"),
        "Should contain plugin.lua (parent fzf matches pattern)"
    );
}

#[test]
fn test_matchdirs_nested_match_shows_children() {
    let temp_dir = create_matchdirs_test_directory();
    let mut options = create_default_options();
    options.pattern_glob = Some(Pattern::new("fzf*").unwrap());
    options.match_dirs = true;

    let result = list_directory_as_string(temp_dir.path(), &options);
    assert!(result.is_ok());

    let output = result.unwrap();

    // project/fzf matches pattern at any depth, so direct children should be shown
    assert!(output.contains("fzf"), "Should contain fzf directory");
    assert!(
        output.contains("plugin.lua"),
        "Should contain plugin.lua (parent fzf matches pattern)"
    );
}

#[test]
fn test_matchdirs_all_directories_shown() {
    let temp_dir = create_matchdirs_test_directory();
    let mut options = create_default_options();
    options.pattern_glob = Some(Pattern::new("fzf*").unwrap());
    options.match_dirs = true;

    let result = list_directory_as_string(temp_dir.path(), &options);
    assert!(result.is_ok());

    let output = result.unwrap();

    // All directories should be shown (directories never filtered by pattern)
    assert!(output.contains("fzf_root"), "Should contain fzf_root");
    assert!(output.contains("project"), "Should contain project");
    assert!(output.contains("sub"), "Should contain sub directories");
}

#[test]
fn test_matchdirs_with_prune_keeps_matched_empty() {
    let temp_dir = tempdir().unwrap();
    let temp_path = temp_dir.path();

    // Create empty directory that matches pattern
    fs::create_dir_all(temp_path.join("fzf_empty")).unwrap();
    // Create non-matching directory with non-matching content
    fs::create_dir_all(temp_path.join("other")).unwrap();
    fs::write(temp_path.join("other").join("file.rs"), "x").unwrap();

    let mut options = create_default_options();
    options.pattern_glob = Some(Pattern::new("fzf*").unwrap());
    options.match_dirs = true;
    options.prune = true;

    let result = list_directory_as_string(temp_dir.path(), &options);
    assert!(result.is_ok());

    let output = result.unwrap();

    // Matched empty directory should NOT be pruned
    assert!(
        output.contains("fzf_empty"),
        "Should contain fzf_empty (matched, not pruned)"
    );
    // Non-matching directory with non-matching content should be pruned
    assert!(
        !output.contains("other"),
        "Should not contain other (no matching content)"
    );
}

#[test]
fn test_matchdirs_fromfile_depth1_contents_shown() {
    let temp_dir = tempdir().unwrap();
    let listing_file = temp_dir.path().join("listing.txt");

    // Create file listing similar to filesystem test structure
    let content = "fzf_root/\nfzf_root/init.lua\nfzf_root/sub/\nfzf_root/sub/nested.lua\nproject/\nproject/fzf/\nproject/fzf/plugin.lua\n";
    fs::write(&listing_file, content).unwrap();

    let mut options = create_default_options();
    options.pattern_glob = Some(Pattern::new("fzf*").unwrap());
    options.match_dirs = true;
    options.from_file = true;

    let result = list_directory_as_string(&listing_file, &options);
    assert!(result.is_ok());

    let output = result.unwrap();

    // fzf_root matches at depth 1, so init.lua should be shown
    assert!(output.contains("fzf_root"), "Should contain fzf_root");
    assert!(
        output.contains("init.lua"),
        "Should contain init.lua (parent matches at depth 1)"
    );
}

#[test]
fn test_matchdirs_fromfile_nested_match_shows_children() {
    let temp_dir = tempdir().unwrap();
    let listing_file = temp_dir.path().join("listing.txt");

    let content = "fzf_root/\nfzf_root/init.lua\nfzf_root/sub/\nfzf_root/sub/nested.lua\nproject/\nproject/fzf/\nproject/fzf/plugin.lua\n";
    fs::write(&listing_file, content).unwrap();

    let mut options = create_default_options();
    options.pattern_glob = Some(Pattern::new("fzf*").unwrap());
    options.match_dirs = true;
    options.from_file = true;

    let result = list_directory_as_string(&listing_file, &options);
    assert!(result.is_ok());

    let output = result.unwrap();

    // nested.lua parent is "sub" which doesn't match, should not be shown
    assert!(
        !output.contains("nested.lua"),
        "Should not contain nested.lua (parent sub doesn't match)"
    );
    // plugin.lua parent is "fzf" which matches fzf*, should be shown
    assert!(
        output.contains("plugin.lua"),
        "Should contain plugin.lua (parent fzf matches pattern)"
    );
}

#[test]
fn test_matchdirs_fromfile_prune_keeps_matched() {
    let temp_dir = tempdir().unwrap();
    let listing_file = temp_dir.path().join("listing.txt");

    // fzf_empty is empty but matches pattern
    let content = "fzf_empty/\nother/\nother/file.rs\n";
    fs::write(&listing_file, content).unwrap();

    let mut options = create_default_options();
    options.pattern_glob = Some(Pattern::new("fzf*").unwrap());
    options.match_dirs = true;
    options.prune = true;
    options.from_file = true;

    let result = list_directory_as_string(&listing_file, &options);
    assert!(result.is_ok());

    let output = result.unwrap();

    // Matched empty directory should NOT be pruned
    assert!(
        output.contains("fzf_empty"),
        "Should contain fzf_empty (matched, not pruned)"
    );
    // Non-matching directory with non-matching content should be pruned
    assert!(
        !output.contains("other"),
        "Should not contain other (no matching content)"
    );
}

#[test]
fn test_matchdirs_depth1_dir_shows_children() {
    let temp_dir = tempdir().unwrap();
    let temp_path = temp_dir.path();

    fs::create_dir_all(temp_path.join("wrapper").join("my_mod")).unwrap();
    fs::write(
        temp_path.join("wrapper").join("my_mod").join("file.txt"),
        "x",
    )
    .unwrap();

    let mut options = create_default_options();
    options.pattern_glob = Some(Pattern::new("*_mod").unwrap());
    options.match_dirs = true;

    let result = list_directory_as_string(temp_dir.path(), &options);
    let output = result.unwrap();

    assert!(output.contains("my_mod"), "Should contain matched dir");
    assert!(
        output.contains("file.txt"),
        "Should contain direct child of matched dir at depth 1"
    );
}

#[test]
fn test_matchdirs_depth2_dir_shows_children() {
    let temp_dir = tempdir().unwrap();
    let temp_path = temp_dir.path();

    fs::create_dir_all(temp_path.join("a").join("b").join("my_mod")).unwrap();
    fs::write(
        temp_path
            .join("a")
            .join("b")
            .join("my_mod")
            .join("deep.txt"),
        "x",
    )
    .unwrap();

    let mut options = create_default_options();
    options.pattern_glob = Some(Pattern::new("*_mod").unwrap());
    options.match_dirs = true;

    let result = list_directory_as_string(temp_dir.path(), &options);
    let output = result.unwrap();

    assert!(output.contains("my_mod"), "Should contain matched dir");
    assert!(
        output.contains("deep.txt"),
        "Should contain direct child of matched dir at depth 2"
    );
}

#[test]
fn test_matchdirs_nested_matched_dirs() {
    let temp_dir = tempdir().unwrap();
    let temp_path = temp_dir.path();

    fs::create_dir_all(temp_path.join("outer_mod").join("inner_mod")).unwrap();
    fs::write(temp_path.join("outer_mod").join("outer.txt"), "x").unwrap();
    fs::write(
        temp_path
            .join("outer_mod")
            .join("inner_mod")
            .join("inner.txt"),
        "x",
    )
    .unwrap();

    let mut options = create_default_options();
    options.pattern_glob = Some(Pattern::new("*_mod").unwrap());
    options.match_dirs = true;

    let result = list_directory_as_string(temp_dir.path(), &options);
    let output = result.unwrap();

    assert!(
        output.contains("outer.txt"),
        "Should contain direct child of outer_mod"
    );
    assert!(
        output.contains("inner.txt"),
        "Should contain direct child of inner_mod"
    );
}

#[test]
fn test_matchdirs_no_cascade() {
    let temp_dir = tempdir().unwrap();
    let temp_path = temp_dir.path();

    fs::create_dir_all(temp_path.join("my_mod").join("sub")).unwrap();
    fs::write(temp_path.join("my_mod").join("direct.txt"), "x").unwrap();
    fs::write(
        temp_path.join("my_mod").join("sub").join("grandchild.txt"),
        "x",
    )
    .unwrap();

    let mut options = create_default_options();
    options.pattern_glob = Some(Pattern::new("*_mod").unwrap());
    options.match_dirs = true;

    let result = list_directory_as_string(temp_dir.path(), &options);
    let output = result.unwrap();

    assert!(
        output.contains("direct.txt"),
        "Should contain direct child of matched dir"
    );
    assert!(
        !output.contains("grandchild.txt"),
        "Should not contain grandchild (no cascade through non-matching sub)"
    );
}

#[test]
fn test_prune_correct_last_connector() {
    let temp_dir = tempdir().unwrap();
    let temp_path = temp_dir.path();

    fs::create_dir_all(temp_path.join("keep")).unwrap();
    fs::create_dir_all(temp_path.join("prune_me")).unwrap();
    fs::write(temp_path.join("keep").join("match.rs"), "x").unwrap();

    let mut options = create_default_options();
    options.pattern_glob = Some(Pattern::new("*.rs").unwrap());
    options.prune = true;

    let result = list_directory_as_string(temp_dir.path(), &options);
    let output = result.unwrap();

    assert!(output.contains("keep"), "Should contain keep dir");
    assert!(
        !output.contains("prune_me"),
        "Should not contain pruned empty dir"
    );

    let lines: Vec<&str> = output.lines().collect();
    let keep_line = lines.iter().find(|l| l.contains("keep")).unwrap();
    assert!(
        keep_line.contains("\u{2514}"),
        "Last surviving entry should use last-item connector"
    );
}

#[test]
fn test_dir_only_report_no_file_count() {
    let temp_dir = create_test_directory();
    let mut options = create_default_options();
    options.dir_only = true;

    let result = list_directory_as_string(temp_dir.path(), &options);
    let output = result.unwrap();

    let last_line = output.lines().last().unwrap();
    assert!(
        last_line.contains("director"),
        "Report should mention directories"
    );
    assert!(
        !last_line.contains("file"),
        "Report should not mention files in -d mode"
    );
}

#[test]
fn test_dir_only_prune_no_op() {
    let temp_dir = tempdir().unwrap();
    let temp_path = temp_dir.path();

    fs::create_dir_all(temp_path.join("match_dir")).unwrap();
    fs::create_dir_all(temp_path.join("other_dir")).unwrap();

    let mut options_no_prune = create_default_options();
    options_no_prune.dir_only = true;
    options_no_prune.pattern_glob = Some(Pattern::new("match*").unwrap());
    options_no_prune.match_dirs = true;

    let mut options_prune = create_default_options();
    options_prune.dir_only = true;
    options_prune.pattern_glob = Some(Pattern::new("match*").unwrap());
    options_prune.match_dirs = true;
    options_prune.prune = true;

    let output_no_prune = list_directory_as_string(temp_dir.path(), &options_no_prune).unwrap();
    let output_prune = list_directory_as_string(temp_dir.path(), &options_prune).unwrap();

    assert_eq!(
        output_no_prune, output_prune,
        "-d --prune should be a no-op (prune disabled in dir-only mode)"
    );
}

#[test]
fn test_matchdirs_fromfile_depth1_shows_children() {
    let temp_dir = tempdir().unwrap();
    let listing_file = temp_dir.path().join("listing.txt");

    let content = "wrapper/\nwrapper/my_mod/\nwrapper/my_mod/file.txt\n";
    fs::write(&listing_file, content).unwrap();

    let mut options = create_default_options();
    options.pattern_glob = Some(Pattern::new("*_mod").unwrap());
    options.match_dirs = true;
    options.from_file = true;

    let result = list_directory_as_string(&listing_file, &options);
    let output = result.unwrap();

    assert!(output.contains("my_mod"), "Should contain matched dir");
    assert!(
        output.contains("file.txt"),
        "Should contain direct child of matched dir"
    );
}

#[test]
fn test_matchdirs_fromfile_no_cascade() {
    let temp_dir = tempdir().unwrap();
    let listing_file = temp_dir.path().join("listing.txt");

    let content = "my_mod/\nmy_mod/direct.txt\nmy_mod/sub/\nmy_mod/sub/grandchild.txt\n";
    fs::write(&listing_file, content).unwrap();

    let mut options = create_default_options();
    options.pattern_glob = Some(Pattern::new("*_mod").unwrap());
    options.match_dirs = true;
    options.from_file = true;

    let result = list_directory_as_string(&listing_file, &options);
    let output = result.unwrap();

    assert!(
        output.contains("direct.txt"),
        "Should contain direct child of matched dir"
    );
    assert!(
        !output.contains("grandchild.txt"),
        "Should not contain grandchild (no cascade through non-matching sub)"
    );
}

#[test]
fn test_dir_only_fromfile_report() {
    let temp_dir = tempdir().unwrap();
    let listing_file = temp_dir.path().join("listing.txt");

    let content = "dir1/\ndir1/file.txt\ndir2/\n";
    fs::write(&listing_file, content).unwrap();

    let mut options = create_default_options();
    options.dir_only = true;
    options.from_file = true;

    let result = list_directory_as_string(&listing_file, &options);
    let output = result.unwrap();

    let last_line = output.lines().last().unwrap();
    assert!(
        last_line.contains("director"),
        "Report should mention directories"
    );
    assert!(
        !last_line.contains("file"),
        "Report should not mention files in -d mode"
    );
}

#[cfg(unix)]
#[test]
fn test_classify_symlink() {
    use std::os::unix::fs::symlink;

    let temp_dir = tempdir().unwrap();
    let temp_path = temp_dir.path();

    fs::write(temp_path.join("target.txt"), "content").unwrap();
    symlink(temp_path.join("target.txt"), temp_path.join("link.txt")).unwrap();

    let mut options = create_default_options();
    options.classify = true;

    let result = list_directory_as_string(temp_dir.path(), &options);
    assert!(result.is_ok());

    let output = result.unwrap();
    assert!(
        output.contains("link.txt@"),
        "Symlink should have @ indicator"
    );
}

#[test]
fn test_dirs_first_with_sort_by_time() {
    let temp_dir = create_test_directory();
    let mut options = create_default_options();
    options.dirs_first = true;
    options.sort_by_time = true;

    let result = list_directory(temp_dir.path(), &options);
    assert!(result.is_ok());
}

#[test]
fn test_fromfile_dirs_first() {
    let temp_dir = tempdir().unwrap();
    let listing_file = temp_dir.path().join("listing.txt");

    let content = "file1.txt\ndir1/\nfile2.txt\ndir2/\ndir2/nested.txt\n";
    fs::write(&listing_file, content).unwrap();

    let mut options = create_default_options();
    options.dirs_first = true;
    options.from_file = true;

    let result = list_directory_as_string(&listing_file, &options);
    assert!(result.is_ok());

    let output = result.unwrap();
    let lines: Vec<&str> = output.lines().collect();

    let dir1_pos = lines.iter().position(|l| l.contains("dir1"));
    let dir2_pos = lines
        .iter()
        .position(|l| l.contains("dir2") && !l.contains("nested"));
    let file1_pos = lines.iter().position(|l| l.contains("file1"));

    if let (Some(d1), Some(d2), Some(f1)) = (dir1_pos, dir2_pos, file1_pos) {
        assert!(d1 < f1 || d2 < f1, "Directories should appear before files");
    }
}

fn fromfile_listing() -> (tempfile::TempDir, PathBuf) {
    let temp_dir = tempdir().unwrap();
    let listing_file = temp_dir.path().join("listing.txt");
    let content = "\
dir1/
dir1/file1.rs
dir1/file2.txt
dir1/sub/
dir1/sub/nested.rs
dir2/
dir2/archive.zip
dir2/image.png
dir2/readme
file_root.log
";
    fs::write(&listing_file, content).unwrap();
    (temp_dir, listing_file)
}

fn fromfile_options() -> TreeOptions {
    let mut options = create_default_options();
    options.from_file = true;
    options
}

#[rstest]
#[case::icons("icons")]
#[case::classify("classify")]
#[case::full_path("full_path")]
#[case::ascii("ascii")]
#[case::no_indent("no_indent")]
#[case::level_1("level_1")]
fn test_virtual_tree_display_options(#[case] option_name: &str) {
    let (_td, listing_file) = fromfile_listing();
    let mut options = fromfile_options();

    match option_name {
        "icons" => options.icons = true,
        "classify" => options.classify = true,
        "full_path" => options.full_path = true,
        "ascii" => options.ascii = true,
        "no_indent" => options.no_indent = true,
        "level_1" => options.level = Some(1),
        _ => unreachable!(),
    }

    let output = list_directory_as_string(&listing_file, &options).unwrap();

    match option_name {
        "icons" => {
            // Assert the glyph, not the filename: a name-only assertion passes
            // with icons off, or with every entry given the wrong icon.
            let line_for = |name: &str| {
                output
                    .lines()
                    .find(|l| l.ends_with(name))
                    .unwrap_or_else(|| panic!("no line ending in {name:?} in:\n{output}"))
            };
            assert!(
                line_for("dir1").contains('\u{1F4C1}'),
                "virtual directories should use the directory icon, got: {:?}",
                line_for("dir1")
            );
            assert!(
                line_for("sub").contains('\u{1F4C1}'),
                "nested virtual directories should use the directory icon, got: {:?}",
                line_for("sub")
            );
            assert!(
                !line_for("file1.rs").contains('\u{1F4C1}'),
                "files should not use the directory icon, got: {:?}",
                line_for("file1.rs")
            );
        }
        "classify" => {
            assert!(output.contains("dir1/"), "Dirs should get trailing /");
            assert!(output.contains("dir2/"), "Dirs should get trailing /");
            assert!(output.contains("sub/"), "Nested dir should get trailing /");
        }
        "full_path" => {
            assert!(
                output.contains("dir1/file1.rs"),
                "Should show full path dir1/file1.rs"
            );
            assert!(
                output.contains("dir1/sub/nested.rs"),
                "Should show full path dir1/sub/nested.rs"
            );
        }
        "ascii" => {
            assert!(
                output.contains("|--") || output.contains("`--"),
                "Should use ASCII connectors"
            );
            assert!(
                !output.contains("\u{251c}") && !output.contains("\u{2514}"),
                "Should not contain Unicode connectors"
            );
        }
        "no_indent" => {
            assert!(
                !output.contains("|--") && !output.contains("\u{251c}"),
                "Should not have tree connectors"
            );
            assert!(
                !output.contains("`--") && !output.contains("\u{2514}"),
                "Should not have tree connectors"
            );
        }
        "level_1" => {
            assert!(output.contains("dir1"), "Top-level dir1 should be present");
            assert!(output.contains("dir2"), "Top-level dir2 should be present");
            assert!(
                output.contains("file_root.log"),
                "Top-level file should be present"
            );
            assert!(
                !output.contains("file1.rs"),
                "Nested file1.rs should be absent"
            );
            assert!(
                !output.contains("nested.rs"),
                "Nested nested.rs should be absent"
            );
        }
        _ => unreachable!(),
    }
}

#[test]
fn test_virtual_tree_size_display() {
    let temp_dir = tempdir().unwrap();
    let listing_file = temp_dir.path().join("listing.7z");
    let content = "\
2025-07-26 19:58:52 D....            0            0  mydir
2025-07-26 19:58:52 ....A          512          256  mydir/small.txt
2025-07-26 19:58:52 ....A         2048         1024  mydir/big.txt
";
    fs::write(&listing_file, content).unwrap();

    let mut options = fromfile_options();
    options.print_size = true;

    let output = list_directory_as_string(&listing_file, &options).unwrap();
    assert!(
        output.contains("[512]"),
        "Should show size bracket for small.txt"
    );
    assert!(
        output.contains("[2048]"),
        "Should show size bracket for big.txt"
    );
}

#[test]
fn test_virtual_tree_size_human_readable() {
    let temp_dir = tempdir().unwrap();
    let listing_file = temp_dir.path().join("listing.7z");
    let content = "\
2025-07-26 19:58:52 D....            0            0  mydir
2025-07-26 19:58:52 ....A          512          256  mydir/small.txt
2025-07-26 19:58:52 ....A         2048         1024  mydir/big.txt
";
    fs::write(&listing_file, content).unwrap();

    let mut options = fromfile_options();
    options.print_size = true;
    options.human_readable = true;

    let output = list_directory_as_string(&listing_file, &options).unwrap();
    assert!(
        output.contains(" B]") || output.contains(" KB]"),
        "Human-readable sizes should have unit suffixes, got: {output}"
    );
}

#[test]
fn test_virtual_tree_exclude_pattern() {
    let (_td, listing_file) = fromfile_listing();
    let mut options = fromfile_options();
    options.exclude_patterns = vec![Pattern::new("*.log").unwrap()];

    let output = list_directory_as_string(&listing_file, &options).unwrap();
    assert!(
        !output.contains("file_root.log"),
        "Excluded .log files should be absent"
    );
    assert!(
        output.contains("file1.rs"),
        ".rs files should still be present"
    );
    assert!(
        output.contains("file2.txt"),
        ".txt files should still be present"
    );
}

#[test]
fn test_virtual_tree_pattern_prune() {
    let (_td, listing_file) = fromfile_listing();
    let mut options = fromfile_options();
    options.pattern_glob = Some(Pattern::new("*.rs").unwrap());
    options.prune = true;

    let output = list_directory_as_string(&listing_file, &options).unwrap();
    assert!(
        output.contains("dir1"),
        "dir1 has .rs files, should be present"
    );
    assert!(output.contains("file1.rs"), "file1.rs should be present");
    assert!(output.contains("nested.rs"), "nested.rs should be present");
    assert!(
        output.contains("sub"),
        "sub dir (contains nested.rs) should be present"
    );
    assert!(
        !output.contains("dir2"),
        "dir2 has no .rs files, should be pruned"
    );
    assert!(
        !output.contains("file_root.log"),
        "Non-.rs root file should be absent"
    );
}

#[test]
fn test_filesystem_icons_enabled() {
    let temp_dir = create_test_directory();
    let mut options = create_default_options();
    options.icons = true;

    let result = list_directory_as_string(temp_dir.path(), &options);
    assert!(result.is_ok());

    let output = result.unwrap();
    assert!(!output.is_empty());
    assert!(output.contains("src"));
    assert!(output.contains("README.md"));
}

#[test]
fn test_filesystem_color_file_types() {
    let temp_dir = tempdir().unwrap();
    let temp_path = temp_dir.path();

    fs::create_dir(temp_path.join("subdir")).unwrap();
    fs::write(temp_path.join("archive.tar"), "").unwrap();
    fs::write(temp_path.join("image.png"), "").unwrap();
    fs::write(temp_path.join("code.rs"), "").unwrap();
    fs::write(temp_path.join("noext"), "").unwrap();

    let mut options = create_default_options();
    options.color = true;

    let result = list_directory_as_string(temp_dir.path(), &options);
    assert!(result.is_ok());

    let output = result.unwrap();
    assert!(
        output.contains("\x1B["),
        "Color output should contain ANSI escape codes"
    );
}

#[rstest]
#[case::dirs_first_reverse(true, false, true)]
#[case::sort_by_time_reverse(false, true, true)]
#[case::dirs_first_sort_by_time(true, true, false)]
fn test_sort_combinations(
    #[case] dirs_first: bool,
    #[case] sort_by_time: bool,
    #[case] reverse: bool,
) {
    let temp_dir = create_test_directory();
    let mut options = create_default_options();
    options.dirs_first = dirs_first;
    options.sort_by_time = sort_by_time;
    options.reverse = reverse;

    let output = list_directory_as_string(temp_dir.path(), &options).unwrap();
    assert!(output.contains("src"), "Output should contain 'src' dir");
    assert!(
        output.contains("Cargo.toml"),
        "Output should contain 'Cargo.toml'"
    );
    assert!(
        output.contains("2 directories"),
        "Report should show 2 directories, got: {output}"
    );
}

#[cfg(unix)]
#[test]
fn test_classify_executable() {
    use std::os::unix::fs::PermissionsExt;

    let temp_dir = tempdir().unwrap();
    let temp_path = temp_dir.path();

    let exec_path = temp_path.join("run.sh");
    fs::write(&exec_path, "#!/bin/sh").unwrap();
    fs::set_permissions(&exec_path, std::fs::Permissions::from_mode(0o755)).unwrap();

    fs::write(temp_path.join("data.txt"), "content").unwrap();

    let mut options = create_default_options();
    options.classify = true;

    let result = list_directory_as_string(temp_dir.path(), &options);
    assert!(result.is_ok());

    let output = result.unwrap();
    assert!(
        output.contains("run.sh*"),
        "Executable file should have * indicator"
    );
    assert!(
        !output.contains("data.txt*"),
        "Non-executable file should not have * indicator"
    );
}

#[test]
fn deep_pruning_keeps_only_the_final_matching_branch() {
    let root = tempdir().unwrap();
    let dir = root.path().join("d/".repeat(25));
    fs::create_dir_all(&dir).unwrap();
    fs::write(dir.join("keep.rs"), "").unwrap();
    fs::create_dir(root.path().join("z")).unwrap();
    let mut listing = NamedTempFile::new().unwrap();
    writeln!(listing, "{}keep.rs\nz/drop.log", "d/".repeat(25)).unwrap();
    let mut options = create_default_options();
    options.pattern_glob = Some(Pattern::new("*.rs").unwrap());
    options.prune = true;
    options.file_limit = Some(u64::MAX);
    let live = list_directory_as_string(root.path(), &options).unwrap();
    assert!(live.contains("keep.rs"));
    assert!(live.contains("25 directories, 1 file"));
    assert!(!live.contains("├"));
    options.from_file = true;
    let virtual_output = list_directory_as_string(listing.path(), &options).unwrap();
    assert_eq!(
        live.split_once('\n').unwrap().1,
        virtual_output.split_once('\n').unwrap().1
    );
    options.level = Some(0);
    assert!(!list_directory_as_string(listing.path(), &options)
        .unwrap()
        .contains("keep.rs"));
    options.from_file = false;
    options.prune = false;
    assert!(list_directory_as_string(root.path(), &options)
        .unwrap()
        .contains("0 directories, 0 files"));

    options.level = None;
    let unpruned = list_directory_as_string(root.path(), &options).unwrap();
    assert!(unpruned.contains("└── z"));
    assert!(unpruned.contains("keep.rs"));
    assert!(unpruned.contains("26 directories, 1 file"));
}

#[test]
fn prune_respects_ignore_only_filter() {
    let root = tempdir().unwrap();
    fs::create_dir(root.path().join("empty")).unwrap();
    fs::write(root.path().join("empty/drop.log"), "").unwrap();
    fs::write(root.path().join(".gitignore"), "*.log").unwrap();
    let mut options = create_default_options();
    options.prune = true;
    let output = list_with_ignore(root.path(), &options).unwrap();
    assert!(!output.contains("empty"));
    assert!(output.contains("0 directories, 0 files"));
}

#[cfg(unix)]
#[test]
fn symlinked_directory_is_a_filter_leaf_but_counts_as_directory() {
    let root = tempdir().unwrap();
    let path = root.path();
    fs::create_dir(path.join("real")).unwrap();
    fs::write(path.join("real/keep.rs"), "").unwrap();
    std::os::unix::fs::symlink("real", path.join("link")).unwrap();
    let mut options = create_default_options();
    options.dir_only = true;
    let output = list_directory_as_string(path, &options).unwrap();
    assert!(output.contains("link"));
    assert!(output.contains("2 directories"));
    options.dir_only = false;
    options.pattern_glob = Some(Pattern::new("*.rs").unwrap());
    options.prune = true;
    let output = list_directory_as_string(path, &options).unwrap();
    assert!(!output.contains("link"));
    assert!(output.contains("1 directory, 1 file"));
}

#[test]
fn filter_unicode_filenames() {
    let root = tempdir().unwrap();
    for name in [".π.rs", "π.rs", "π.log"] {
        fs::write(root.path().join(name), "").unwrap();
    }
    assert_filtered_filenames(root.path(), "π.rs");
}

// APFS requires valid UTF-8 when creating files.
#[cfg(all(unix, not(target_vendor = "apple")))]
#[test]
fn filter_non_utf8_filenames() {
    use std::os::unix::ffi::OsStrExt;
    let root = tempdir().unwrap();
    for bytes in [b".\xff.rs".as_slice(), b"\xff.rs", b"\xff.log"] {
        fs::write(root.path().join(std::ffi::OsStr::from_bytes(bytes)), "").unwrap();
    }
    assert_filtered_filenames(root.path(), "�.rs");
}

#[cfg(all(unix, not(target_vendor = "apple")))]
#[test]
fn raw_filename_globs_distinguish_literal_replacement_characters() {
    use std::os::unix::ffi::OsStrExt;
    let root = tempdir().unwrap();
    let sub = root.path().join("sub");
    fs::create_dir(&sub).unwrap();
    fs::write(sub.join(std::ffi::OsStr::from_bytes(b"\xff.log")), "raw").unwrap();
    fs::write(sub.join("�.log"), "literal").unwrap();
    fs::write(root.path().join(".gitignore"), "*.log\n").unwrap();

    let mut options = create_default_options();
    options.print_size = true;
    options.pattern_glob = Some(Pattern::new("*.log").unwrap());
    let list = |options: &TreeOptions| list_with_ignore(root.path(), options).unwrap();
    assert!(!list(&options).contains(".log"));

    fs::write(sub.join(".gitignore"), "!/�.log\n").unwrap();
    let output = list(&options);
    assert!(output.contains("7B]"));
    assert!(!output.contains("3B]"));

    fs::write(sub.join(".gitignore"), "!/?.log\n/�.log\n").unwrap();
    let output = list(&options);
    assert!(output.contains("3B]"));
    assert!(!output.contains("7B]"));
    options.exclude_patterns = vec![Pattern::new("�.log").unwrap()];
    assert!(list(&options).contains("3B]"));
    options.pattern_glob = Some(Pattern::new("�.log").unwrap());
    assert!(!list(&options).contains(".log"));
}

fn assert_filtered_filenames(root: &std::path::Path, visible: &str) {
    let hidden = format!(".{visible}");
    let mut options = create_default_options();
    options.pattern_glob = Some(Pattern::new("*.rs").unwrap());
    let output = list_directory_as_string(root, &options).unwrap();
    assert!(output.contains(visible));
    assert!(!output.contains(&hidden));
    assert!(output.contains("1 file"));
    options.all_files = true;
    let output = list_directory_as_string(root, &options).unwrap();
    assert!(output.contains(&hidden));
    assert!(output.contains("2 files"));
}

#[cfg(windows)]
#[test]
fn hidden_attribute_requires_all_files() {
    let root = tempdir().unwrap();
    let file = root.path().join("hidden.txt");
    fs::write(&file, "").unwrap();
    assert!(std::process::Command::new("attrib")
        .arg("+h")
        .arg(&file)
        .status()
        .unwrap()
        .success());
    let mut options = create_default_options();
    assert!(!list_directory_as_string(root.path(), &options)
        .unwrap()
        .contains("hidden.txt"));
    options.all_files = true;
    assert!(list_directory_as_string(root.path(), &options)
        .unwrap()
        .contains("hidden.txt"));
}

#[test]
fn file_limit_counts_ignore_files_before_nested_filtering() {
    let dir = tempdir().unwrap();
    let child = dir.path().join("nested");
    fs::create_dir(&child).unwrap();
    fs::write(child.join(".ignore"), "drop.rs\n").unwrap();
    fs::write(child.join("drop.rs"), "").unwrap();
    fs::write(child.join("keep.rs"), "").unwrap();
    for prune in [false, true] {
        let mut options = create_default_options();
        options.prune = prune;
        options.file_limit = Some(2);
        let skipped = list_with_ignore(dir.path(), &options).unwrap();
        assert!(!skipped.contains("keep.rs"));
        assert!(!skipped.contains("drop.rs"));
        assert_eq!(skipped.contains("nested"), !prune);

        options.file_limit = Some(3);
        let shown = list_with_ignore(dir.path(), &options).unwrap();
        assert!(shown.contains("keep.rs"));
        assert!(!shown.contains("drop.rs"));
    }
}
