use ansi_term::Colour::{Blue, Cyan, Green, Red, Yellow};
use is_executable::IsExecutable;
use std::fs;
use std::path::Path;

// Colorize the tree output based on the file type and extension.
pub fn colorize(entry: &fs::DirEntry, text: &str) -> String {
    let file_type = match entry.file_type() {
        Ok(ft) => ft,
        Err(_) => return text.to_string(), // Return original text if file type fails
    };

    let path = entry.path();
    colorize_path(&path, file_type, text)
}

pub(crate) fn colorize_path(path: &Path, file_type: fs::FileType, text: &str) -> String {
    // Use is_executable crate for cross-platform check
    let is_exec = path.is_executable();
    let extension = path.extension().and_then(|ext| ext.to_str());

    colorize_entry_name(
        text,
        file_type.is_dir(),
        file_type.is_symlink(),
        is_exec,
        extension,
    )
}

// Colorize an entry that has no filesystem metadata (--fromfile). Symlink and
// executable state are unknown for parsed listings, so only directory and
// extension rules apply.
pub(crate) fn colorize_virtual_path(path: &Path, is_dir: bool, text: &str) -> String {
    let extension = path.extension().and_then(|ext| ext.to_str());
    colorize_entry_name(text, is_dir, false, false, extension)
}

fn colorize_entry_name(
    text: &str,
    is_dir: bool,
    is_symlink: bool,
    is_exec: bool,
    extension: Option<&str>,
) -> String {
    if is_dir {
        Blue.bold().paint(text).to_string()
    } else if is_symlink {
        Cyan.paint(text).to_string()
    } else if is_exec {
        Green.paint(text).to_string()
    } else if let Some(extension) = extension {
        // Convert extension to lowercase once
        match extension.to_lowercase().as_str() {
            // Archives
            "tar" | "gz" | "xz" | "bz2" | "zip" | "7z" => Red.paint(text).to_string(),
            // Images
            "jpg" | "jpeg" | "bmp" | "gif" | "png" => Yellow.paint(text).to_string(),
            // Default: no color for other extensions
            _ => text.to_string(),
        }
    } else {
        // Default: no color if no extension or invalid UTF-8
        text.to_string()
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
