use rust_tree::rust_tree::display::{colorize, format_permissions_unix};
use std::fs;
use tempfile::tempdir;

#[test]
fn test_colorize_directory() {
    let tmp = tempdir().unwrap();
    fs::create_dir(tmp.path().join("dir")).unwrap();
    let entry = fs::read_dir(tmp.path()).unwrap().next().unwrap().unwrap();
    let colored = colorize(&entry, "dir");
    assert!(colored.contains("dir"));
    assert!(colored.contains("\x1b["));
}

#[cfg(unix)]
#[test]
fn test_format_permissions_unix() {
    // Test various permission combinations with correct signature
    let formatted_755 = format_permissions_unix(0o755, false);
    let formatted_644 = format_permissions_unix(0o644, false);
    let formatted_777 = format_permissions_unix(0o777, false);
    let formatted_000 = format_permissions_unix(0o000, false);

    // Check that permissions are formatted correctly (with file type indicator)
    assert_eq!(formatted_755, "[-rwxr-xr-x]");
    assert_eq!(formatted_644, "[-rw-r--r--]");
    assert_eq!(formatted_777, "[-rwxrwxrwx]");
    assert_eq!(formatted_000, "[----------]");
}

#[cfg(unix)]
#[test]
fn test_format_permissions_directory_vs_file() {
    // Test directory vs file indicator
    let file_perms = format_permissions_unix(0o644, false);
    let dir_perms = format_permissions_unix(0o755, true);

    assert_eq!(file_perms, "[-rw-r--r--]");
    assert_eq!(dir_perms, "[drwxr-xr-x]");
}

#[cfg(unix)]
#[test]
fn test_format_permissions_special_bits() {
    assert_eq!(format_permissions_unix(0o1755, true), "[drwxr-xr-t]");
    assert_eq!(format_permissions_unix(0o2755, true), "[drwxr-sr-x]");
    assert_eq!(format_permissions_unix(0o4755, false), "[-rwsr-xr-x]");
    assert_eq!(format_permissions_unix(0o7600, false), "[-rwS--S--T]");
    assert_eq!(format_permissions_unix(0o010600, false), "[prw-------]");
    assert_eq!(format_permissions_unix(0o140600, false), "[srw-------]");
    assert_eq!(format_permissions_unix(0o120777, false), "[lrwxrwxrwx]");
}

#[cfg(not(unix))]
#[test]
fn test_format_permissions_non_unix() {
    // Test non-Unix platforms return empty string
    let result = format_permissions_unix(0o755, false);
    assert_eq!(result, "");
}

#[test]
fn test_colorize_edge_cases() {
    let tmp = tempdir().unwrap();
    fs::write(tmp.path().join("sample.txt"), "test").unwrap();
    let entry = fs::read_dir(tmp.path()).unwrap().next().unwrap().unwrap();
    let entry = &entry;
    {
        let edge_cases = [
            "",
            "a",
            "a_very_long_filename_that_might_cause_issues.extension",
            "file-with-special_chars.123",
            "file.with.multiple.dots",
            "UPPERCASE.EXT",
        ];

        for text in edge_cases {
            let result = colorize(entry, text);
            assert!(result.len() >= text.len());
        }
    }
}

fn find_entry(dir: &std::path::Path, name: &str) -> fs::DirEntry {
    fs::read_dir(dir)
        .unwrap()
        .flatten()
        .find(|e| e.file_name() == name)
        .unwrap()
}

#[cfg(unix)]
#[test]
fn test_colorize_symlink() {
    use std::os::unix::fs as unix_fs;

    let dir = tempdir().unwrap();
    let target = dir.path().join("target");
    fs::write(&target, "").unwrap();
    unix_fs::symlink(&target, dir.path().join("link")).unwrap();

    let entry = find_entry(dir.path(), "link");
    let result = colorize(&entry, "link");
    assert!(
        result.contains("\x1B["),
        "symlink should have ANSI color, got: {result}"
    );
}

#[cfg(unix)]
#[test]
fn test_colorize_executable() {
    use std::os::unix::fs::PermissionsExt;

    let dir = tempdir().unwrap();
    let file = dir.path().join("run");
    fs::write(&file, "").unwrap();
    fs::set_permissions(&file, fs::Permissions::from_mode(0o755)).unwrap();

    let entry = find_entry(dir.path(), "run");
    let result = colorize(&entry, "run");
    assert!(
        result.contains("\x1B["),
        "executable should have ANSI color, got: {result}"
    );
}

#[test]
fn test_colorize_no_extension() {
    let dir = tempdir().unwrap();
    let file = dir.path().join("Makefile");
    fs::write(&file, "").unwrap();

    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        fs::set_permissions(&file, fs::Permissions::from_mode(0o644)).unwrap();
    }

    let entry = find_entry(dir.path(), "Makefile");
    let result = colorize(&entry, "Makefile");
    assert_eq!(
        result, "Makefile",
        "no-extension file should have no ANSI color"
    );
}
