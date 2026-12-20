// Comprehensive integration tests for tree functionality
// Tests all major features with actual binary execution

use assert_cmd::Command;
use std::fs;
use tempfile::TempDir;

fn cmd() -> Command {
    Command::cargo_bin("tree").unwrap()
}

fn create_test_structure() -> TempDir {
    let temp_dir = TempDir::new().unwrap();
    let root = temp_dir.path();

    // Create test directory structure
    fs::create_dir_all(root.join("src")).unwrap();
    fs::create_dir_all(root.join("tests")).unwrap();
    fs::create_dir_all(root.join("docs")).unwrap();
    fs::create_dir_all(root.join(".git")).unwrap();

    fs::write(root.join("README.md"), "# Test").unwrap();
    fs::write(root.join("src/main.rs"), "fn main() {}").unwrap();
    fs::write(root.join("src/lib.rs"), "// lib").unwrap();
    fs::write(root.join("tests/test.rs"), "// test").unwrap();
    fs::write(root.join("docs/guide.md"), "# Guide").unwrap();
    fs::write(root.join(".gitignore"), "target/").unwrap();

    temp_dir
}

fn output_contains(output: &[u8], text: &str) -> bool {
    String::from_utf8_lossy(output).contains(text)
}

fn output_not_contains(output: &[u8], text: &str) -> bool {
    !output_contains(output, text)
}

#[test]
fn test_basic_directory_listing() {
    let temp_dir = create_test_structure();

    let output = cmd()
        .arg(temp_dir.path())
        .assert()
        .success()
        .get_output()
        .stdout
        .clone();

    assert!(output_contains(&output, "README.md"));
    assert!(output_contains(&output, "src"));
    assert!(output_contains(&output, "tests"));
    assert!(output_contains(&output, "docs"));
}

#[test]
fn test_hidden_files() {
    let temp_dir = create_test_structure();

    // Without -a flag
    let output_no_hidden = cmd()
        .arg(temp_dir.path())
        .assert()
        .success()
        .get_output()
        .stdout
        .clone();

    assert!(output_not_contains(&output_no_hidden, ".git"));
    assert!(output_not_contains(&output_no_hidden, ".gitignore"));

    // With -a flag
    let output_with_hidden = cmd()
        .args(["-a", temp_dir.path().to_str().unwrap()])
        .assert()
        .success()
        .get_output()
        .stdout
        .clone();

    assert!(output_contains(&output_with_hidden, ".git"));
    assert!(output_contains(&output_with_hidden, ".gitignore"));
}

#[test]
fn test_depth_control() {
    let temp_dir = create_test_structure();

    // Level 1 - should see directories but not their contents
    let output_l1 = cmd()
        .args(["-L", "1", temp_dir.path().to_str().unwrap()])
        .assert()
        .success()
        .get_output()
        .stdout
        .clone();

    assert!(output_contains(&output_l1, "src"));
    assert!(output_not_contains(&output_l1, "main.rs"));

    // Level 2 - should see file contents
    let output_l2 = cmd()
        .args(["-L", "2", temp_dir.path().to_str().unwrap()])
        .assert()
        .success()
        .get_output()
        .stdout
        .clone();

    assert!(output_contains(&output_l2, "src"));
    assert!(output_contains(&output_l2, "main.rs"));
}

#[test]
fn test_directories_only() {
    let temp_dir = create_test_structure();

    let output = cmd()
        .args(["-d", temp_dir.path().to_str().unwrap()])
        .assert()
        .success()
        .get_output()
        .stdout
        .clone();

    assert!(output_contains(&output, "src"));
    assert!(output_contains(&output, "tests"));
    assert!(output_contains(&output, "docs"));
    assert!(output_not_contains(&output, "README.md"));
    assert!(output_not_contains(&output, "main.rs"));
}

#[test]
fn test_file_sizes() {
    let temp_dir = create_test_structure();

    // Size in bytes
    let output_bytes = cmd()
        .args(["-s", temp_dir.path().to_str().unwrap()])
        .assert()
        .success()
        .get_output()
        .stdout
        .clone();

    // Should contain file sizes (exact numbers may vary)
    let output_str = String::from_utf8_lossy(&output_bytes);
    assert!(output_str.chars().any(|c| c.is_ascii_digit())); // Should contain some numbers

    // Human readable sizes
    let output_human = cmd()
        .args(["-H", temp_dir.path().to_str().unwrap()])
        .assert()
        .success()
        .get_output()
        .stdout
        .clone();

    assert!(output_contains(&output_human, "B")); // Should show bytes unit
}

#[test]
fn test_include_pattern_matching() {
    let temp_dir = create_test_structure();

    // Include pattern
    let output_include = cmd()
        .args(["-P", "*.md", temp_dir.path().to_str().unwrap()])
        .assert()
        .success()
        .get_output()
        .stdout
        .clone();

    assert!(output_contains(&output_include, "README.md"));
    assert!(output_contains(&output_include, "guide.md"));
    assert!(output_not_contains(&output_include, "main.rs"));
    assert!(output_not_contains(&output_include, ".gitignore"));

    // Pipe-separated include pattern
    let output_pipe_include = cmd()
        .args(["-P", "src|docs", temp_dir.path().to_str().unwrap()])
        .assert()
        .success()
        .get_output()
        .stdout
        .clone();

    // since -P wild card pattern only applies to files
    // our output should just contain the dir names
    // since the prune flag wasn't provided
    assert!(output_contains(&output_pipe_include, "src"));
    assert!(output_contains(&output_pipe_include, "docs"));
    assert!(output_contains(&output_pipe_include, "tests"));

    assert!(output_not_contains(&output_pipe_include, "README.md"));
    assert!(output_not_contains(&output_pipe_include, "guide.md"));
    assert!(output_not_contains(&output_pipe_include, "main.rs"));
    assert!(output_not_contains(&output_pipe_include, ".gitignore"));

    let output_pipe_include = cmd()
        .args([
            "--prune",
            "-P",
            "src|docs",
            temp_dir.path().to_str().unwrap(),
        ])
        .assert()
        .success()
        .get_output()
        .stdout
        .clone();

    // same as above but with prune, output should be empty
    assert!(output_not_contains(&output_pipe_include, "src"));
    assert!(output_not_contains(&output_pipe_include, "docs"));
    assert!(output_not_contains(&output_pipe_include, "tests"));

    assert!(output_not_contains(&output_pipe_include, "README.md"));
    assert!(output_not_contains(&output_pipe_include, "guide.md"));
    assert!(output_not_contains(&output_pipe_include, "main.rs"));
    assert!(output_not_contains(&output_pipe_include, ".gitignore"));

    let output_pipe_include = cmd()
        .args([
            "--prune",
            "-P",
            "src|docs",
            "--matchdirs",
            temp_dir.path().to_str().unwrap(),
        ])
        .assert()
        .success()
        .get_output()
        .stdout
        .clone();

    // pattern now applys to dirs as well
    assert!(output_contains(&output_pipe_include, "src"));
    assert!(output_contains(&output_pipe_include, "docs"));
    assert!(output_contains(&output_pipe_include, "guide.md"));
    assert!(output_contains(&output_pipe_include, "main.rs"));

    assert!(output_not_contains(&output_pipe_include, "tests"));
    assert!(output_not_contains(&output_pipe_include, "README.md"));
    assert!(output_not_contains(&output_pipe_include, ".gitignore"));

    let output_include = cmd()
        .args(["--prune", "-P", "*.rs", temp_dir.path().to_str().unwrap()])
        .assert()
        .success()
        .get_output()
        .stdout
        .clone();

    // pattern applies to only files
    assert!(output_contains(&output_include, "src"));
    assert!(output_contains(&output_include, "tests"));
    assert!(output_contains(&output_include, "main.rs"));
    assert!(output_contains(&output_include, "test.rs"));

    assert!(output_not_contains(&output_include, "docs"));
    assert!(output_not_contains(&output_include, "README.md"));
    assert!(output_not_contains(&output_include, ".gitignore"));

    let output_pipe_include = cmd()
        .args([
            "--prune",
            "-P",
            "*.rs|*.md",
            temp_dir.path().to_str().unwrap(),
        ])
        .assert()
        .success()
        .get_output()
        .stdout
        .clone();

    // patterns applies to only files
    assert!(output_contains(&output_pipe_include, "src"));
    assert!(output_contains(&output_pipe_include, "tests"));
    assert!(output_contains(&output_pipe_include, "main.rs"));
    assert!(output_contains(&output_pipe_include, "test.rs"));

    assert!(output_contains(&output_pipe_include, "docs"));
    assert!(output_contains(&output_pipe_include, "README.md"));
    assert!(output_not_contains(&output_pipe_include, ".gitignore"));

    // Leading/trailing pipes should still include files
    let output_pipe_include_edge = cmd()
        .args([
            "--prune",
            "-P",
            "|*.rs|*.md|",
            temp_dir.path().to_str().unwrap(),
        ])
        .assert()
        .success()
        .get_output()
        .stdout
        .clone();

    assert!(output_contains(&output_pipe_include_edge, "src"));
    assert!(output_contains(&output_pipe_include_edge, "tests"));
    assert!(output_contains(&output_pipe_include_edge, "main.rs"));
    assert!(output_contains(&output_pipe_include_edge, "test.rs"));

    assert!(output_contains(&output_pipe_include_edge, "docs"));
    assert!(output_contains(&output_pipe_include_edge, "README.md"));
    assert!(output_not_contains(&output_pipe_include_edge, ".gitignore"));

    // Consecutive pipes (empty segment between them) should be ignored
    let output_pipe_include_consecutive = cmd()
        .args([
            "--prune",
            "-P",
            "*.rs||*.md",
            temp_dir.path().to_str().unwrap(),
        ])
        .assert()
        .success()
        .get_output()
        .stdout
        .clone();

    assert!(output_contains(&output_pipe_include_consecutive, "src"));
    assert!(output_contains(&output_pipe_include_consecutive, "tests"));
    assert!(output_contains(&output_pipe_include_consecutive, "main.rs"));
    assert!(output_contains(&output_pipe_include_consecutive, "test.rs"));

    assert!(output_contains(&output_pipe_include_consecutive, "docs"));
    assert!(output_contains(
        &output_pipe_include_consecutive,
        "README.md"
    ));
    assert!(output_not_contains(
        &output_pipe_include_consecutive,
        ".gitignore"
    ));
}

#[test]
fn exclude_path_is_relative_to_the_listed_root() {
    let tmp = TempDir::new().unwrap();
    let root = tmp.path().join("project");
    for (dir, file) in [
        ("rust/target", "excluded"),
        ("other/target", "visible"),
        ("nested/rust/target", "deeper"),
    ] {
        fs::create_dir_all(root.join(dir)).unwrap();
        fs::write(root.join(dir).join(file), "").unwrap();
    }

    cmd()
        .args(["-i", "--exclude", "rust/target"])
        .arg(root)
        .assert()
        .success()
        .stdout(
            "project\nnested\nrust\ntarget\ndeeper\nother\ntarget\nvisible\nrust\n\n6 directories, 2 files\n",
        );
}

#[test]
fn exclude_recursive_glob_matches_zero_or_more_levels_under_the_named_root() {
    cmd()
        .args(["--fromfile", "-i", "-f", "--noreport"])
        .args(["-I", "rust/**/target"])
        .write_stdin(
            "rust/target/drop\nrust/a/b/target/drop\nother/target/keep\nnested/rust/target/keep\n",
        )
        .assert()
        .success()
        .stdout(
            ".\nnested\nnested/rust\nnested/rust/target\nnested/rust/target/keep\n\
             other\nother/target\nother/target/keep\nrust\nrust/a\nrust/a/b\n",
        );
}

#[test]
fn fromfile_exclude_combines_paths_and_names_before_pruning() {
    cmd()
        .args(["--fromfile", "-i", "--prune", "-I", "rust/target|*.tmp"])
        .args(["-I", "rust/*.log"])
        .write_stdin(
            "rust/target/drop\nother/target/keep\nrust/drop.log\nrust/src/keep.log\nrust/cache/drop.tmp\n",
        )
        .assert()
        .success()
        .stdout(".\nother\ntarget\nkeep\nrust\nsrc\nkeep.log\n\n4 directories, 2 files\n");
}

#[test]
fn test_exclude_pattern_matching() {
    let temp_dir = create_test_structure();
    // Exclude pattern
    let output_exclude = cmd()
        .args(["-I", "*.rs", temp_dir.path().to_str().unwrap()])
        .assert()
        .success()
        .get_output()
        .stdout
        .clone();

    assert!(output_contains(&output_exclude, "README.md"));
    assert!(output_not_contains(&output_exclude, "main.rs"));
    assert!(output_not_contains(&output_exclude, "test.rs"));

    // Pipe-separated exclude pattern
    let output_pipe_exclude = cmd()
        .args(["-I", "src|docs", temp_dir.path().to_str().unwrap()])
        .assert()
        .success()
        .get_output()
        .stdout
        .clone();

    // Both directories should be excluded
    assert!(output_not_contains(&output_pipe_exclude, "src"));
    assert!(output_not_contains(&output_pipe_exclude, "docs"));

    // Other entries should still exist
    assert!(output_contains(&output_pipe_exclude, "tests"));
    assert!(output_contains(&output_pipe_exclude, "README.md"));

    // Leading/trailing pipes should still exclude both dirs
    let output_pipe_edges = cmd()
        .args(["-I", "|src|docs|", temp_dir.path().to_str().unwrap()])
        .assert()
        .success()
        .get_output()
        .stdout
        .clone();
    assert!(output_not_contains(&output_pipe_edges, "src"));
    assert!(output_not_contains(&output_pipe_edges, "docs"));

    // Other entries should still exist
    assert!(output_contains(&output_pipe_edges, "tests"));
    assert!(output_contains(&output_pipe_edges, "README.md"));

    // Consecutive pipes (empty segment between them) should be ignored
    let output_double_pipe = cmd()
        .args(["-I", "src||docs", temp_dir.path().to_str().unwrap()])
        .assert()
        .success()
        .get_output()
        .stdout
        .clone();
    assert!(output_not_contains(&output_double_pipe, "src"));
    assert!(output_not_contains(&output_double_pipe, "docs"));

    // Other entries should still exist
    assert!(output_contains(&output_double_pipe, "tests"));
    assert!(output_contains(&output_double_pipe, "README.md"));
}

#[test]
fn test_ascii_mode() {
    let temp_dir = create_test_structure();

    let output = cmd()
        .args(["-A", temp_dir.path().to_str().unwrap()])
        .assert()
        .success()
        .get_output()
        .stdout
        .clone();

    let output_str = String::from_utf8_lossy(&output);

    assert!(
        !output_str.contains('\u{251c}')
            && !output_str.contains('\u{2514}')
            && !output_str.contains('\u{2502}'),
        "-A must not emit Unicode box-drawing characters:\n{output_str}"
    );

    // Only the final child of a level gets the corner connector; the rest get
    // the tee. Asserting that split -- rather than "some connector appears" --
    // is what catches the two glyphs being swapped.
    let top_level: Vec<&str> = output_str
        .lines()
        .filter(|l| l.starts_with("|-- ") || l.starts_with("`-- "))
        .collect();
    assert!(
        top_level.len() > 1,
        "fixture should produce several top-level entries:\n{output_str}"
    );

    let (last, rest) = top_level.split_last().unwrap();
    assert!(
        last.starts_with("`-- "),
        "last entry should use the corner connector, got {last:?}"
    );
    assert!(
        rest.iter().all(|l| l.starts_with("|-- ")),
        "only the last entry should use the corner connector:\n{output_str}"
    );
}

#[test]
fn test_color_options() {
    let temp_dir = create_test_structure();

    // Force color on
    cmd()
        .args(["-C", temp_dir.path().to_str().unwrap()])
        .assert()
        .success();

    // Force color off
    cmd()
        .args(["-n", temp_dir.path().to_str().unwrap()])
        .assert()
        .success();
}

#[test]
fn test_full_path() {
    let temp_dir = create_test_structure();

    let output = cmd()
        .args(["-f", temp_dir.path().to_str().unwrap()])
        .assert()
        .success()
        .get_output()
        .stdout
        .clone();

    assert!(output_contains(&output, temp_dir.path().to_str().unwrap()));
}

#[test]
fn test_sort_options() {
    let temp_dir = create_test_structure();

    // Sort by time
    cmd()
        .args(["-t", temp_dir.path().to_str().unwrap()])
        .assert()
        .success();

    // Reverse sort
    cmd()
        .args(["-r", temp_dir.path().to_str().unwrap()])
        .assert()
        .success();

    // Both together
    cmd()
        .args(["-tr", temp_dir.path().to_str().unwrap()])
        .assert()
        .success();
}

#[test]
fn test_modification_date() {
    let temp_dir = create_test_structure();

    let output = cmd()
        .args(["-D", temp_dir.path().to_str().unwrap()])
        .assert()
        .success()
        .get_output()
        .stdout
        .clone();

    assert!(output_contains(&output, "202")); // Should contain year
}

#[test]
fn test_classify() {
    let temp_dir = create_test_structure();

    let output = cmd()
        .args(["-F", temp_dir.path().to_str().unwrap()])
        .assert()
        .success()
        .get_output()
        .stdout
        .clone();

    assert!(output_contains(&output, "/")); // Directories should have trailing /
}

#[test]
fn test_no_report() {
    let temp_dir = create_test_structure();

    // With report (default)
    let with_report = cmd()
        .arg(temp_dir.path())
        .assert()
        .success()
        .get_output()
        .stdout
        .clone();

    // Without report
    let without_report = cmd()
        .args(["--noreport", temp_dir.path().to_str().unwrap()])
        .assert()
        .success()
        .get_output()
        .stdout
        .clone();

    let with_str = String::from_utf8_lossy(&with_report);
    let without_str = String::from_utf8_lossy(&without_report);

    // With report should contain summary
    assert!(with_str.contains("directories") || with_str.contains("files"));
    // Without report should not contain summary numbers
    assert!(without_str.len() < with_str.len());
}

#[test]
fn test_output_to_file() {
    let temp_dir = create_test_structure();
    let output_file = temp_dir.path().join("output.txt");

    cmd()
        .args([
            "-o",
            output_file.to_str().unwrap(),
            temp_dir.path().to_str().unwrap(),
        ])
        .assert()
        .success();

    // Check that output file was created and contains expected content
    assert!(output_file.exists());
    let content = fs::read_to_string(&output_file).unwrap();
    assert!(content.contains("README.md"));
    assert!(content.contains("src"));
}

#[test]
fn test_fromfile_basic() {
    // Test basic fromfile functionality with simple paths
    let simple_paths = "src/\nsrc/main.rs\nsrc/lib.rs\ntests/\ntests/test.rs\n";

    let output = cmd()
        .arg("--fromfile")
        .arg(".")
        .write_stdin(simple_paths)
        .assert()
        .success()
        .get_output()
        .stdout
        .clone();

    assert!(output_contains(&output, "src"));
    assert!(output_contains(&output, "main.rs"));
    assert!(output_contains(&output, "tests"));
}

#[test]
fn test_fromfile_color_outputs_ansi_codes() {
    let simple_paths = "src/\nsrc/main.rs\narchive.zip\nlogo.png\n";

    let output = cmd()
        .args(["--fromfile", "--color", "--noreport", "."])
        .write_stdin(simple_paths)
        .assert()
        .success()
        .get_output()
        .stdout
        .clone();

    let stdout = String::from_utf8_lossy(&output).to_string();

    // Each type gets the same colour the filesystem renderer uses.
    assert!(
        stdout.contains("\x1B[1;34msrc\x1B[0m"),
        "directories should be blue+bold under --fromfile --color, got: {stdout:?}"
    );
    assert!(
        stdout.contains("\x1B[31marchive.zip\x1B[0m"),
        "archives should be red under --fromfile --color, got: {stdout:?}"
    );
    assert!(
        stdout.contains("\x1B[33mlogo.png\x1B[0m"),
        "images should be yellow under --fromfile --color, got: {stdout:?}"
    );
}

#[test]
fn test_fromfile_no_color_overrides_color() {
    let simple_paths = "src/\nsrc/main.rs\narchive.zip\nlogo.png\n";

    let run = |args: &[&str]| -> String {
        let output = cmd()
            .args(args)
            .write_stdin(simple_paths)
            .assert()
            .success()
            .get_output()
            .stdout
            .clone();
        String::from_utf8_lossy(&output).to_string()
    };

    // Differential: asserting only the *absence* of ANSI would have passed
    // before #68 was fixed, when the virtual renderer never colorized at all.
    // Pinning both sides makes this a test of precedence rather than emptiness.
    let colored = run(&["--fromfile", "--color", "--noreport", "."]);
    let overridden = run(&["--fromfile", "--color", "--no-color", "--noreport", "."]);

    assert!(
        colored.contains('\x1B'),
        "--color alone should emit ANSI under --fromfile, got: {colored:?}"
    );
    assert!(
        !overridden.contains('\x1B'),
        "--no-color should override --color under --fromfile, got: {overridden:?}"
    );
}

#[test]
fn test_fromfile_color_excludes_size_and_classify() {
    // tar-style listing so entries carry sizes
    let tar_listing = "drwxr-xr-x user/group 0 2023-01-01 12:00 src\n\
                       -rw-r--r-- user/group 123 2023-01-01 12:00 archive.zip\n";

    let output = cmd()
        .args(["--fromfile", "--color", "-s", "-F", "--noreport", "."])
        .write_stdin(tar_listing)
        .assert()
        .success()
        .get_output()
        .stdout
        .clone();

    let stdout = String::from_utf8_lossy(&output).to_string();

    // The colour span must wrap the name only; [size] and the classify '/'
    // sit outside it, as they do in filesystem mode.
    assert!(
        stdout.contains("\x1B[31marchive.zip\x1B[0m"),
        "size prefix must stay outside the colour span, got: {stdout:?}"
    );
    assert!(
        stdout.contains("\x1B[1;34msrc\x1B[0m/"),
        "classify indicator must stay outside the colour span, got: {stdout:?}"
    );
}

#[test]
fn test_fromfile_windows_paths() {
    // Test cross-platform path normalization
    let windows_paths = "src\\\nsrc\\main.rs\nsrc\\lib.rs\ntests\\\ntests\\test.rs\n";

    let output = cmd()
        .arg("--fromfile")
        .arg(".")
        .write_stdin(windows_paths)
        .assert()
        .success()
        .get_output()
        .stdout
        .clone();

    assert!(output_contains(&output, "src"));
    assert!(output_contains(&output, "main.rs"));
    assert!(output_contains(&output, "tests"));
}

#[test]
fn test_fromfile_with_flags() {
    let simple_paths = "src/\nsrc/main.rs\nsrc/lib.rs\nREADME.md\n";

    // Test fromfile with directories only
    let output_dirs = cmd()
        .args(["--fromfile", "-d", "."])
        .write_stdin(simple_paths)
        .assert()
        .success()
        .get_output()
        .stdout
        .clone();

    assert!(output_contains(&output_dirs, "src"));
    assert!(output_not_contains(&output_dirs, "main.rs"));
}

#[test]
fn test_fromfile_prune_with_pattern() {
    let paths = "empty_dir/\nhas_txt/\nhas_txt/file.txt\nhas_txt/subdir/\nhas_txt/subdir/nested.txt\nno_txt/\nno_txt/file.rs\n";

    let output = cmd()
        .args(["--fromfile", "--prune", "--pattern", "*.txt", "."])
        .write_stdin(paths)
        .assert()
        .success()
        .get_output()
        .stdout
        .clone();

    assert!(output_contains(&output, "has_txt"));
    assert!(output_contains(&output, "file.txt"));
    assert!(output_contains(&output, "subdir"));
    assert!(output_contains(&output, "nested.txt"));
    assert!(output_not_contains(&output, "empty_dir"));
    assert!(output_not_contains(&output, "no_txt"));
    assert!(output_not_contains(&output, "file.rs"));
}

#[test]
fn test_fromfile_prune_with_exclude() {
    let paths = "logs/\nlogs/app.log\nlogs/error.log\ndata/\ndata/config.txt\ndata/cache.log\n";

    let output = cmd()
        .args(["--fromfile", "--prune", "--exclude", "*.log", "."])
        .write_stdin(paths)
        .assert()
        .success()
        .get_output()
        .stdout
        .clone();

    assert!(output_contains(&output, "data"));
    assert!(output_contains(&output, "config.txt"));
    assert!(output_not_contains(&output, "logs"));
    assert!(output_not_contains(&output, "app.log"));
}

#[test]
fn test_fromfile_prune_nested() {
    let paths = "a/\na/b/\na/b/c/\na/b/c/d/\na/b/c/d/deep.txt\nempty/\n";

    let output = cmd()
        .args(["--fromfile", "--prune", "--pattern", "*.txt", "."])
        .write_stdin(paths)
        .assert()
        .success()
        .get_output()
        .stdout
        .clone();

    assert!(output_contains(&output, "a"));
    assert!(output_contains(&output, "b"));
    assert!(output_contains(&output, "c"));
    assert!(output_contains(&output, "d"));
    assert!(output_contains(&output, "deep.txt"));
    assert!(output_not_contains(&output, "empty"));
}

#[test]
fn test_fromfile_prune_without_filter() {
    let paths = "empty_dir/\nhas_files/\nhas_files/file.txt\n";

    let output = cmd()
        .args(["--fromfile", "--prune", "."])
        .write_stdin(paths)
        .assert()
        .success()
        .get_output()
        .stdout
        .clone();

    assert!(output_contains(&output, "empty_dir"));
    assert!(output_contains(&output, "has_files"));
    assert!(output_contains(&output, "file.txt"));
}

#[test]
fn test_fromfile_prune_filters_hidden_dirs() {
    let paths = ".hidden/\n.hidden/match.txt\nvisible/\nvisible/match.txt\n";

    let output = cmd()
        .args(["--fromfile", "--prune", "--pattern", "*.txt", "."])
        .write_stdin(paths)
        .assert()
        .success()
        .get_output()
        .stdout
        .clone();

    assert!(output_contains(&output, "visible"));
    assert!(output_contains(&output, "match.txt"));
    assert!(output_not_contains(&output, ".hidden"));
}

#[test]
fn test_fromfile_prune_filters_excluded_dirs() {
    let paths = "cache/\ncache/data.txt\nsrc/\nsrc/data.txt\n";

    let output = cmd()
        .args([
            "--fromfile",
            "--prune",
            "--pattern",
            "*.txt",
            "--exclude",
            "cache",
            ".",
        ])
        .write_stdin(paths)
        .assert()
        .success()
        .get_output()
        .stdout
        .clone();

    assert!(output_contains(&output, "src"));
    assert!(output_contains(&output, "data.txt"));
    assert!(output_not_contains(&output, "cache"));
}

#[test]
fn test_error_handling() {
    // Test with non-existent directory - should fail with non-zero exit code
    let dir = tempfile::tempdir().unwrap();
    let result = cmd().arg(dir.path().join("missing")).assert().failure();
    assert!(!result.get_output().stderr.is_empty());

    // Test with invalid level
    cmd().args(["-L", "invalid"]).assert().failure();
}
