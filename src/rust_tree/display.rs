use ansi_term::Colour::{Blue, Cyan, Green, Red, Yellow};
use ansi_term::Style;
use is_executable::IsExecutable;
use std::fs;
use std::path::Path;

// Colorize the tree output based on the file type and extension.
pub fn colorize(entry: &fs::DirEntry, text: &str) -> String {
    let file_type = match entry.file_type() {
        Ok(ft) => ft,
        Err(_) => return text.to_string(), // Return original text if file type fails
    };

    name_style(&entry.path(), file_type.is_dir(), Some(file_type))
        .paint(text)
        .to_string()
}

pub(super) fn name_style(path: &Path, is_dir: bool, file_type: Option<fs::FileType>) -> Style {
    if is_dir {
        Blue.bold()
    } else if file_type.is_some_and(|ft| ft.is_symlink()) {
        Cyan.normal()
    } else if file_type.is_some() && path.is_executable() {
        Green.normal()
    } else if let Some(extension) = path.extension().and_then(|ext| ext.to_str()) {
        match extension.to_lowercase().as_str() {
            "tar" | "gz" | "xz" | "bz2" | "zip" | "7z" => Red.normal(),
            "jpg" | "jpeg" | "bmp" | "gif" | "png" => Yellow.normal(),
            _ => Style::new(),
        }
    } else {
        Style::new()
    }
}

// --- Permissions Formatting (Unix only) ---
#[cfg(unix)]
pub fn format_permissions_unix(mode: u32, is_dir: bool) -> String {
    let mut perms = String::with_capacity(10);
    perms.push(match mode & 0o170000 {
        0o010000 => 'p',
        0o020000 => 'c',
        0o040000 => 'd',
        0o060000 => 'b',
        0o120000 => 'l',
        0o140000 => 's',
        0 if is_dir => 'd',
        _ => '-',
    });
    for (shift, special, marker) in [(6, 0o4000, 's'), (3, 0o2000, 's'), (0, 0o1000, 't')] {
        let bits = mode >> shift;
        perms.push(if bits & 4 != 0 { 'r' } else { '-' });
        perms.push(if bits & 2 != 0 { 'w' } else { '-' });
        perms.push(match (bits & 1 != 0, mode & special != 0) {
            (true, true) => marker,
            (false, true) => marker.to_ascii_uppercase(),
            (true, false) => 'x',
            (false, false) => '-',
        });
    }
    format!("[{perms}]")
}

// Stub for non-Unix platforms
#[cfg(not(unix))]
pub fn format_permissions_unix(_mode: u32, _is_dir: bool) -> String {
    String::new() // No permissions string on non-Unix
}
