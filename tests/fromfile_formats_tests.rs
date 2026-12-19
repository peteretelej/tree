// Comprehensive tests for fromfile.rs archive format parsers
// Tests format detection, parsing, and normalization for TAR, ZIP, 7-Zip, and RAR

use rust_tree::rust_tree::fromfile::{parse_file_listing, read_file_listing};
use std::io::Write;
use tempfile::NamedTempFile;

// Helper function to create a temporary file with content
fn create_temp_file(content: &str) -> NamedTempFile {
    let mut temp_file = NamedTempFile::new().unwrap();
    temp_file.write_all(content.as_bytes()).unwrap();
    temp_file.flush().unwrap();
    temp_file
}

#[test]
fn test_tar_format_detection_and_parsing() {
    // Test a simpler tar format that should work
    let tar_content = r#"drwxr-xr-x user/group 0 2023-01-01 12:00 src
-rw-r--r-- user/group 123 2023-01-01 12:00 src/main.rs"#;

    let lines: Vec<String> = tar_content.lines().map(|s| s.to_string()).collect();
    let entries = parse_file_listing(lines);

    assert_eq!(entries.len(), 2);
    assert!(entries
        .iter()
        .any(|e| e.path == "src/main.rs" && e.size == Some(123)));
}

#[test]
fn test_tar_simple_format() {
    // Test tar -tf format (simple paths only)
    let tar_content = r#"src/
src/main.rs
README.md
tests/
tests/test.rs"#;

    let lines: Vec<String> = tar_content.lines().map(|s| s.to_string()).collect();
    let entries = parse_file_listing(lines);

    assert!(!entries.is_empty());

    // Should infer directories from paths
    let has_src = entries.iter().any(|e| e.path.starts_with("src"));
    let has_tests = entries.iter().any(|e| e.path.starts_with("tests"));

    assert!(has_src);
    assert!(has_tests);
}

#[test]
fn test_zip_format_detection_and_parsing() {
    let listing = "Archive:  test.zip
 Length    Date    Time    Name
---------  ---------- -----   ----
       14  2025-12-09 15:20   src/main.rs
---------                     -------
       14                     1 file";
    let entries = parse_file_listing(listing.lines().map(String::from).collect());
    assert_eq!(entries.len(), 2);
    assert!(entries
        .iter()
        .any(|e| e.path == "src/main.rs" && e.size == Some(14)));
}

#[test]
fn test_7zip_format_detection_and_parsing() {
    // Test 7z l format
    let sevenz_content = r#"7-Zip [64] 16.02 : Copyright (c) 1999-2016 Igor Pavlov : 2016-05-21
Listing archive: test.7z

   Date      Time    Attr         Size   Compressed  Name
------------------- ----- ------------ ------------  ------------------------
2023-01-01 12:00:00 D....            0            0  src
2023-01-01 12:00:00 ....A          123           65  src\main.rs
2023-01-01 12:00:00 ....A         4567         2345  README.md
2023-01-01 12:00:00 D....            0            0  tests
2023-01-01 12:00:00 ....A          890          456  tests\test.rs
------------------- ----- ------------ ------------  ------------------------
                                 5580         2866  5 files, 2 folders"#;

    let lines: Vec<String> = sevenz_content.lines().map(|s| s.to_string()).collect();
    let entries = parse_file_listing(lines);

    assert!(!entries.is_empty());

    // Check path normalization (Windows \ to Unix /)
    let has_normalized_main = entries.iter().any(|e| e.path == "src/main.rs");
    let has_normalized_test = entries.iter().any(|e| e.path == "tests/test.rs");

    assert!(has_normalized_main);
    assert!(has_normalized_test);
}

#[test]
fn test_rar_format_detection_and_parsing() {
    // Test rar l format
    let rar_content = r#"RAR 5.40   Copyright (c) 1993-2016 Alexander Roshal   11 Aug 2016
Archive test.rar

 Attributes      Size     Date   Time   Name
----------- --------- -------- ------ ----
 drwxr-xr-x         0 01-01-23 12:00  src
 -rw-r--r--       123 01-01-23 12:00  src\main.rs
 -rw-r--r--      4567 01-01-23 12:00  README.md
 drwxr-xr-x         0 01-01-23 12:00  tests
 -rw-r--r--       890 01-01-23 12:00  tests\test.rs
----------- --------- -------- ------ ----
              5580                    5"#;

    let lines: Vec<String> = rar_content.lines().map(|s| s.to_string()).collect();
    let entries = parse_file_listing(lines);

    assert!(!entries.is_empty());

    // Check path normalization and directory detection
    let has_src_dir = entries.iter().any(|e| e.path == "src" && e.is_dir);
    let has_normalized_main = entries.iter().any(|e| e.path == "src/main.rs");

    assert!(has_src_dir);
    assert!(has_normalized_main);
}

#[test]
fn test_simple_format_fallback() {
    // Test simple path list (fallback format)
    let simple_content = r#"src/main.rs
src/lib.rs
tests/test.rs
README.md
Cargo.toml"#;

    let lines: Vec<String> = simple_content.lines().map(|s| s.to_string()).collect();
    let entries = parse_file_listing(lines);

    assert!(!entries.is_empty());

    // Should create parent directories
    let has_src = entries.iter().any(|e| e.path == "src" && e.is_dir);
    let has_tests = entries.iter().any(|e| e.path == "tests" && e.is_dir);
    let has_main = entries.iter().any(|e| e.path == "src/main.rs" && !e.is_dir);

    assert!(has_src);
    assert!(has_tests);
    assert!(has_main);
}

#[test]
fn test_path_normalization_windows_to_unix() {
    // Test Windows path normalization in various formats
    let windows_paths = vec![
        "src\\main.rs".to_string(),
        "tests\\integration\\test.rs".to_string(),
        "C:\\Users\\test\\file.txt".to_string(),
        "D:\\project\\src\\lib.rs".to_string(),
    ];

    let entries = parse_file_listing(windows_paths);

    // All paths should be normalized to Unix format
    for entry in &entries {
        assert!(!entry.path.contains('\\'));
        if entry.path.len() >= 2 && entry.path.chars().nth(1) == Some(':') {
            // Drive letters should be handled: C:\path -> C/path
            assert!(
                !entry.path.contains(':')
                    || entry.path.starts_with("C/")
                    || entry.path.starts_with("D/")
            );
        }
    }

    // Check specific normalized paths
    let has_normalized_main = entries.iter().any(|e| e.path == "src/main.rs");
    let has_normalized_integration = entries
        .iter()
        .any(|e| e.path == "tests/integration/test.rs");

    assert!(has_normalized_main);
    assert!(has_normalized_integration);
}

#[test]
fn test_empty_input_handling() {
    // Test empty input
    let empty_lines: Vec<String> = vec![];
    let entries = parse_file_listing(empty_lines);
    // Should be empty
    assert!(entries.is_empty());

    // Test whitespace-only input - these are parsed as simple paths in current implementation
    let whitespace_lines = vec!["   ".to_string(), "\t".to_string(), "".to_string()];
    let entries = parse_file_listing(whitespace_lines);
    assert_eq!(entries.len(), 2);
}

#[test]
fn test_malformed_input_handling() {
    // Test malformed tar lines
    let malformed_tar = vec![
        "drwx".to_string(), // too short
        "not-a-permission-line".to_string(),
        "drwxr-xr-x user/group".to_string(), // missing parts
    ];

    let entries = parse_file_listing(malformed_tar);
    assert_eq!(entries.len(), 4);
    assert!(entries
        .iter()
        .any(|entry| entry.path == "drwxr-xr-x user/group"));
}

#[test]
fn test_mixed_format_detection() {
    // Test input that could be multiple formats
    let mixed_content = vec![
        "Archive: test.zip".to_string(), // ZIP indicator
        "drwxr-xr-x user/group 0 2023-01-01 src/".to_string(), // TAR line
        "src/main.rs".to_string(),       // Simple path
    ];

    let entries = parse_file_listing(mixed_content);
    assert!(entries
        .iter()
        .any(|entry| entry.path == "Archive: test.zip"));
    assert!(entries.iter().any(|entry| entry.path == "src/main.rs"));
}

#[test]
fn test_large_file_sizes() {
    // Test handling of large file sizes
    let large_size_content = vec![
        "drwxr-xr-x user/group          0 2023-01-01 12:00 src/".to_string(),
        "drwxr-xr-x user/group 1234567890 2023-01-01 12:00 src/large.bin".to_string(),
        "drwxr-xr-x user/group 9876543210123 2023-01-01 12:00 src/huge.dat".to_string(),
    ];

    let entries = parse_file_listing(large_size_content);

    // Should parse large numbers correctly
    let large_file = entries.iter().find(|e| e.path == "src/large.bin");
    let huge_file = entries.iter().find(|e| e.path == "src/huge.dat");

    if let Some(large) = large_file {
        assert!(large.size.is_some());
    }
    if let Some(huge) = huge_file {
        assert!(huge.size.is_some());
    }
}

#[test]
fn test_special_characters_in_paths() {
    // Test paths with special characters
    let special_paths = vec![
        "src/file with spaces.rs".to_string(),
        "tests/file-with-dashes.rs".to_string(),
        "data/file_with_underscores.txt".to_string(),
        "config/file.with.dots.conf".to_string(),
        "unicode/файл.txt".to_string(),
    ];

    let entries = parse_file_listing(special_paths);

    // Should handle special characters correctly
    assert!(!entries.is_empty());
    assert!(entries.iter().any(|e| e.path.contains(" ")));
    assert!(entries.iter().any(|e| e.path.contains("-")));
    assert!(entries.iter().any(|e| e.path.contains("_")));
    assert!(entries.iter().any(|e| e.path.contains(".")));
}

#[test]
fn test_read_file_listing_from_temp_file() {
    // Test reading from an actual file
    let content = "src/main.rs\ntests/test.rs\nREADME.md";
    let temp_file = create_temp_file(content);

    let lines = read_file_listing(temp_file.path()).unwrap();

    assert_eq!(lines.len(), 3);
    assert!(lines.contains(&"src/main.rs".to_string()));
    assert!(lines.contains(&"tests/test.rs".to_string()));
    assert!(lines.contains(&"README.md".to_string()));
}

#[test]
fn test_read_file_listing_empty_lines() {
    // Test file with empty lines and whitespace
    let content = "src/main.rs\n\n  \ntests/test.rs\n\t\nREADME.md\n";
    let temp_file = create_temp_file(content);

    let lines = read_file_listing(temp_file.path()).unwrap();

    // Should skip empty lines and whitespace-only lines
    assert_eq!(lines.len(), 3);
    assert!(lines.iter().all(|line| !line.trim().is_empty()));
}

#[test]
fn test_file_entry_directory_inference() {
    // Test that directories are correctly inferred from file paths
    let paths = vec![
        "src/nested/deep/file.rs".to_string(),
        "tests/integration/http/client.rs".to_string(),
    ];

    let entries = parse_file_listing(paths);

    // Should create all parent directories
    let has_src = entries.iter().any(|e| e.path == "src" && e.is_dir);
    let has_nested = entries.iter().any(|e| e.path == "src/nested" && e.is_dir);
    let has_deep = entries
        .iter()
        .any(|e| e.path == "src/nested/deep" && e.is_dir);
    let has_integration = entries
        .iter()
        .any(|e| e.path == "tests/integration" && e.is_dir);
    let has_http = entries
        .iter()
        .any(|e| e.path == "tests/integration/http" && e.is_dir);

    assert!(has_src);
    assert!(has_nested);
    assert!(has_deep);
    assert!(has_integration);
    assert!(has_http);
}

#[test]
fn test_windows_paths_with_spaces_not_detected_as_zip() {
    // Regression test for issue #39
    // Windows paths with multiple spaces should not be detected as ZIP format
    let windows_paths = vec![
        r"C:\Windows\Temp\dir dir dir\directory directory".to_string(),
        r"D:\Program Files\My App\data files\config.txt".to_string(),
        r"E:\Users\John Doe\Documents\My Documents\file.txt".to_string(),
    ];

    let entries = parse_file_listing(windows_paths);

    // Should be parsed as simple paths, not ZIP
    // Windows drive letters get normalized (C: -> C)
    assert!(!entries.is_empty());
    assert!(entries.iter().any(|e| e.path.contains("dir dir dir")));
    assert!(entries.iter().any(|e| e.path.contains("Program Files")));
    assert!(entries.iter().any(|e| e.path.contains("John Doe")));
}

#[test]
fn test_windows_path_with_multiple_space_segments() {
    // Regression test for issue #39
    // The specific case from the issue report
    let path = vec![r"C:\Windows\Temp\dir dir dir\directory directory".to_string()];

    let entries = parse_file_listing(path);

    // Should produce entries, not an empty tree
    assert!(!entries.is_empty());

    // Should have the nested directory structure
    let paths: Vec<&str> = entries.iter().map(|e| e.path.as_str()).collect();
    assert!(paths.iter().any(|p| p.contains("dir dir dir")));
    assert!(paths.iter().any(|p| p.contains("directory directory")));
}

#[test]
fn bare_parents_are_directories_in_either_order() {
    for input in [[".", "./src", "./src/leaf"], ["./src/leaf", "./src", "."]] {
        let entries = parse_file_listing(input.map(String::from).to_vec());
        assert_eq!(entries.len(), 2);
        assert!(entries.iter().any(|e| e.path == "src" && e.is_dir));
    }
}

#[test]
fn directory_sizes_depend_on_explicit_records_in_either_order() {
    for (parent, child, size) in [
        (
            "drwxr-xr-x user/group 4096 2023-01-01 12:00 src/",
            "-rw-r--r-- user/group 12 2023-01-01 12:00 src/main.rs",
            Some(4096),
        ),
        (
            "0 2023-01-01 12:00 src/",
            "12 2023-01-01 12:00 src/main.rs",
            Some(0),
        ),
        (
            "42 2023-01-01 12:00 src",
            "12 2023-01-01 12:00 src/main.rs",
            None,
        ),
    ] {
        for rows in [[parent, child], [child, parent]] {
            let entries = parse_file_listing(rows.map(String::from).to_vec());
            let parent = entries.iter().find(|e| e.path == "src").unwrap();
            assert!(parent.is_dir);
            assert_eq!(parent.size, size);
        }
    }
}

#[test]
fn archive_sizes_hide_only_zero_placeholders_on_nonempty_directories() {
    use rust_tree::rust_tree::{options::TreeOptions, traversal::list_directory_as_string};
    let listing = create_temp_file(
        "0 2023-01-01 12:00 empty/
0 2023-01-01 12:00 src/
12 2023-01-01 12:00 src/main.rs
0 2023-01-01 12:00 docs/readme
4096 2023-01-01 12:00 docs/",
    );
    let options = TreeOptions {
        from_file: true,
        print_size: true,
        no_indent: true,
        no_report: true,
        ..Default::default()
    };
    let output = list_directory_as_string(listing.path(), &options).unwrap();
    assert_eq!(
        output,
        ".\n[4096]  docs\n[0]  readme\n[0]  empty\nsrc\n[12]  main.rs\n"
    );
}

#[test]
fn plain_names_do_not_select_an_archive_format() {
    let names = [
        "Attributes",
        "D....",
        "....A",
        "2024 notes: meeting minutes and action items draft.txt",
        "中:note",
        "📁:item",
        "a:b.txt",
    ];
    let entries = parse_file_listing(names.map(String::from).to_vec());
    for name in names {
        assert!(entries.iter().any(|e| e.path == name), "{name}");
    }
}

#[test]
fn isolated_archive_columns_and_rows_are_plain_filenames() {
    for name in [
        "Length Date Time Name",
        "12 2025-12-09 15:20 notes",
        "12 Defl:N 8 33% 2025-12-09 15:20 12345678 notes",
        "Date Time Attr Size Compressed Name",
        "2025-12-09 15:20:00 ....A 12 8 notes",
        "Attributes Size Date Time Name",
        "..A.... 12 2025-12-09 15:20 notes",
        "-rw-r--r-- 0 me staff 12 Dec 9 15:20 notes",
    ] {
        let names = ["README.md", name, "src/main.rs"];
        let entries = parse_file_listing(names.map(String::from).to_vec());
        assert_eq!(entries.len(), 4, "{name}");
        assert!(entries
            .iter()
            .any(|entry| entry.path == "src" && entry.is_dir));
        for file in names {
            assert!(
                entries
                    .iter()
                    .any(|entry| entry.path == file && !entry.is_dir),
                "{file}"
            );
        }
    }
}

#[test]
fn verbose_zip_headers_and_footer_are_not_filenames() {
    let listing = "Archive:  sample.zip
 Length Method Size Cmpr Date Time CRC-32 Name
-------- ------ ------- ---- ---------- ----- -------- ----
12 Defl:N 8 33% 2025-12-09 15:20 12345678  two words
-------- ------ ------- ---- ---------- ----- -------- ----
12 8 33% 1 file";
    let entries = parse_file_listing(listing.lines().map(String::from).collect());
    assert_eq!(entries.len(), 1);
    assert_eq!(entries[0].path, "two words");
    assert_eq!(entries[0].size, Some(12));
}

#[test]
fn strip_only_initial_bom_and_collapse_separators() {
    let file = create_temp_file("\u{feff} lead \r\n//server//share///leaf\r\n\u{feff}next\n");
    let lines = read_file_listing(file.path()).unwrap();
    assert_eq!(lines[0], " lead ");
    assert_eq!(lines[2], "\u{feff}next");
    let entries = parse_file_listing(lines);
    assert_eq!(entries.len(), 5);
    assert!(entries.iter().any(|e| e.path == "server/share/leaf"));
}

#[test]
fn archive_names_retain_spaces_and_summary_words() {
    for (input, path) in [
        (
            "12 Defl:N 8 33% 2025-12-09 15:20 12345678  my  profiles",
            "my  profiles",
        ),
        ("12 2025-12-09 15:20   my  profiles", "my  profiles"),
        (
            "2025-07-26 19:58:52 ....A           12               42 files, more",
            "42 files, more",
        ),
        ("..A.... 12 2025-07-26 19:58 my  name", "my  name"),
        (
            "-r--r--r--  0 me staff 12 Dec  9 15:20 my  name",
            "my  name",
        ),
        (
            "-r--r--r-- me/staff 12 2025-12-09 15:20 my  name",
            "my  name",
        ),
    ] {
        let entries = parse_file_listing(vec![input.to_owned()]);
        assert_eq!(entries.len(), 1, "{input}");
        assert_eq!(entries[0].path, path, "{input}");
        assert_eq!(entries[0].size, Some(12), "{input}");
    }
}

#[test]
fn headerless_archive_detection_skips_empty_lines_only() {
    let row = "-rw-r--r-- me/staff 12 2025-12-09 15:20:00 note.txt";
    let entries = parse_file_listing(vec![String::new(), row.into(), String::new()]);
    assert_eq!(entries.len(), 1);
    assert_eq!(entries[0].path, "note.txt");
    assert_eq!(entries[0].size, Some(12));

    let plain = parse_file_listing(vec![row.into(), "   ".into()]);
    assert!(plain.iter().any(|e| e.path == "   "));
    assert!(plain.iter().all(|e| e.size.is_none()));
}

#[test]
fn fractional_seconds_are_specific_to_gnu_tar() {
    use rust_tree::rust_tree::fromfile::{parse_tar_verbose_line, parse_zip_simple_line};
    let row = |time: &str| format!("-rw-r--r-- me/staff 12 2025-12-09 {time} two  words");
    for time in ["15:20", "15:20:00", "15:20:00.1", "15:20:00.123456789"] {
        let entries = parse_file_listing(vec![row(time)]);
        assert_eq!(entries.len(), 1, "{time}");
        assert_eq!(entries[0].path, "two  words");
        assert_eq!(entries[0].size, Some(12));
    }
    for time in ["15:20.1", "15:20:00.", "15:20:00.a", "15:20:00.1.2"] {
        assert!(parse_tar_verbose_line(&row(time)).is_none(), "{time}");
    }
    assert!(parse_zip_simple_line("12 2025-12-09 15:20:00.1 note.txt").is_none());
}

#[test]
fn special_entries_and_plain_tar_names() {
    use rust_tree::rust_tree::fromfile::{parse_rar_line, parse_tar_line};
    for name in ["docs/readme", "lib/mod.rs", "-a"] {
        assert_eq!(parse_tar_line(name).unwrap().path, name);
    }
    for line in [
        "crw-rw---- me/group 1,3 2025-12-09 15:20 node",
        "hrw-rw---- me/group 0 2025-12-09 15:20 node link to other",
    ] {
        assert_eq!(parse_tar_line(line).unwrap().path, "node");
    }
    assert!(
        parse_rar_line("...D... 0 2025-12-09 15:20 dir")
            .unwrap()
            .is_dir
    );
    assert!(parse_rar_line("...A... 0 2025-12-09 15:20 invalid").is_none());
}

#[test]
fn output_opens_only_after_input_validation() {
    let dir = tempfile::tempdir().unwrap();
    let out = dir.path().join("listing");
    std::fs::write(&out, "src/file.txt\n").unwrap();
    for args in [vec!["--fromfile"], vec!["-f"], vec![]] {
        let output = std::process::Command::new(env!("CARGO_BIN_EXE_tree"))
            .args(args)
            .arg("-o")
            .arg(&out)
            .arg(dir.path().join("missing"))
            .output()
            .unwrap();
        assert!(!output.status.success());
        assert_eq!(std::fs::read_to_string(&out).unwrap(), "src/file.txt\n");
    }
    let output = std::process::Command::new(env!("CARGO_BIN_EXE_tree"))
        .args(["--fromfile", "-o"])
        .arg(&out)
        .arg(&out)
        .output()
        .unwrap();
    assert!(output.status.success());
    let rendered = std::fs::read_to_string(out).unwrap();
    assert!(rendered.contains("file.txt") && rendered.contains("1 directory"));
}
