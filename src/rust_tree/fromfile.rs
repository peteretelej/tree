use crate::rust_tree::options::TreeOptions;
use std::collections::HashMap;
use std::fs::File;
use std::io::{self, BufRead, BufReader};
use std::path::Path;

#[derive(Debug, Clone)]
pub struct FileEntry {
    pub path: String,
    pub is_dir: bool,
    pub size: Option<u64>,
}

pub struct VirtualTree {
    pub entries: Vec<FileEntry>,
    pub root_name: String,
}

pub fn read_file_listing<P: AsRef<Path>>(input_path: P) -> io::Result<Vec<String>> {
    let path = input_path.as_ref();
    let reader: Box<dyn BufRead> = if path.to_str() == Some(".") {
        Box::new(BufReader::new(io::stdin()))
    } else {
        Box::new(BufReader::new(File::open(path)?))
    };

    let mut lines = Vec::new();
    for (index, line) in reader.lines().enumerate() {
        let mut line = line?;
        if index == 0 && line.starts_with('\u{feff}') {
            line.remove(0);
        }
        if !line.trim().is_empty() {
            lines.push(line);
        }
    }
    Ok(lines)
}

type RowParser = fn(&str) -> Option<FileEntry>;

pub fn parse_file_listing(lines: Vec<String>) -> Vec<FileEntry> {
    // A single valid column heading or record can also be a plain filename.
    for pair in lines.windows(2) {
        let separator = pair[1].trim();
        if !separator.starts_with("---") || !separator.bytes().all(|b| b == b'-' || b == b' ') {
            continue;
        }
        let columns: Vec<_> = pair[0].split_whitespace().collect();
        let parse: RowParser = match columns.as_slice() {
            ["Date", "Time", "Attr", "Size", "Compressed", "Name"] => parse_7z_line,
            ["Attributes", "Size", "Date", "Time", "Name"]
            | ["Attributes", "Size", "Packed", "Ratio", "Date", "Time", "Checksum", "Name"] => {
                parse_rar_line
            }
            ["Length", "Date", "Time", "Name"]
            | ["Length", "Method", "Size", "Cmpr", "Date", "Time", "CRC-32", "Name"] => {
                parse_zip_line
            }
            _ => continue,
        };
        return collect_entries(lines, parse);
    }
    let parsers: [RowParser; 4] = [
        parse_7z_line,
        parse_rar_line,
        parse_zip_line,
        parse_tar_verbose_line,
    ];
    for parse in parsers {
        if lines
            .iter()
            .all(|line| line.is_empty() || parse(line).is_some())
        {
            return collect_entries(lines, parse);
        }
    }
    parse_simple_paths(lines)
}

fn collect_entries(lines: Vec<String>, parse: RowParser) -> Vec<FileEntry> {
    let mut entries: HashMap<String, FileEntry> = HashMap::new();
    for entry in lines.iter().filter_map(|line| parse(line)) {
        if entry.path.is_empty() || entry.path == "." {
            continue;
        }
        for (end, _) in entry.path.match_indices('/') {
            let parent = &entry.path[..end];
            if let Some(existing) = entries.get_mut(parent) {
                if !existing.is_dir {
                    existing.is_dir = true;
                    existing.size = None;
                }
            } else {
                entries.insert(
                    parent.to_owned(),
                    FileEntry {
                        path: parent.to_owned(),
                        is_dir: true,
                        size: None,
                    },
                );
            }
        }
        if let Some(existing) = entries.get(&entry.path) {
            if existing.is_dir && (!entry.is_dir || entry.size.is_none()) {
                continue;
            }
        }
        entries.insert(entry.path.clone(), entry);
    }
    entries.into_values().collect()
}

pub fn parse_simple_paths(lines: Vec<String>) -> Vec<FileEntry> {
    collect_entries(lines, parse_tar_simple_line)
}

pub fn parse_tar_listing(lines: Vec<String>) -> Vec<FileEntry> {
    collect_entries(lines, parse_tar_line)
}

pub fn parse_tar_line(line: &str) -> Option<FileEntry> {
    if line.trim().is_empty() {
        return None;
    }
    parse_tar_verbose_line(line).or_else(|| parse_tar_simple_line(line))
}

fn unix_mode(mode: &str) -> bool {
    let mode = mode.trim_end_matches(['+', '@', '.']);
    mode.len() == 10
        && matches!(
            mode.as_bytes()[0],
            b'-' | b'd' | b'l' | b'h' | b'p' | b'b' | b'c' | b's'
        )
        && mode[1..].bytes().all(|b| b"rwxstST-".contains(&b))
}

pub fn parse_tar_verbose_line(line: &str) -> Option<FileEntry> {
    let fields: Vec<_> = line.split_whitespace().take(10).collect();
    if fields.len() < 6 || !unix_mode(fields[0]) {
        return None;
    }
    let kind = fields[0].as_bytes()[0];
    // BSD lists link count, owner and group separately. GNU combines owner/group.
    let bsd = fields[1].parse::<u64>().is_ok();
    let size_index = if bsd { 4 } else { 2 };
    let extra = usize::from(fields[size_index].ends_with(','));
    let name_index = if bsd { 8 } else { 5 } + extra;
    if bsd {
        fields.get(name_index - 2)?.parse::<u8>().ok()?;
    } else if !gnu_tar_date_time(fields.get(name_index - 2)?, fields.get(name_index - 1)?) {
        return None;
    }
    let name = &line[field_offset(line, name_index)?..];
    let path = match kind {
        b'l' => name.split_once(" -> ").map_or(name, |(path, _)| path),
        b'h' => name.split_once(" link to ").map_or(name, |(path, _)| path),
        _ => name,
    };
    Some(FileEntry {
        path: normalize_path(path.trim_end_matches('/')),
        is_dir: kind == b'd',
        size: fields[size_index].parse().ok(),
    })
}

/// Byte offset at which the `n`th (zero-based) whitespace-separated field of
/// `line` begins, so trailing fields can be read verbatim rather than being
/// reassembled from split parts.
fn field_offset(line: &str, n: usize) -> Option<usize> {
    let mut offset = 0;
    let mut rest = line;
    for _ in 0..n {
        let field_start = rest.find(|c: char| !c.is_whitespace())?;
        offset += field_start;
        rest = &rest[field_start..];

        let field_end = rest.find(char::is_whitespace)?;
        offset += field_end;
        rest = &rest[field_end..];
    }
    Some(offset + rest.find(|c: char| !c.is_whitespace())?)
}

pub fn parse_tar_simple_line(line: &str) -> Option<FileEntry> {
    let is_dir = line.ends_with(['/', '\\']);
    let clean_path = if is_dir {
        line.trim_end_matches(['/', '\\'])
    } else {
        line
    };

    if clean_path.is_empty() {
        return None;
    }

    Some(FileEntry {
        path: normalize_path(clean_path),
        is_dir,
        size: None,
    })
}

fn gnu_tar_date_time(date: &str, time: &str) -> bool {
    let Some((whole, fraction)) = time.split_once('.') else {
        return date_time(date, time);
    };
    whole.len() == 8
        && whole.split(':').count() == 3
        && !fraction.is_empty()
        && fraction.bytes().all(|b| b.is_ascii_digit())
        && date_time(date, whole)
}

fn date_time(date: &str, time: &str) -> bool {
    fn numeric_fields(value: &str, separator: char, count: usize) -> bool {
        value.split(separator).count() == count
            && value
                .split(separator)
                .all(|f| matches!(f.len(), 2 | 4) && f.bytes().all(|b| b.is_ascii_digit()))
    }
    numeric_fields(date, '-', 3) && (numeric_fields(time, ':', 2) || numeric_fields(time, ':', 3))
}

pub fn parse_zip_listing(lines: Vec<String>) -> Vec<FileEntry> {
    collect_entries(lines, parse_zip_line)
}

fn parse_zip_line(line: &str) -> Option<FileEntry> {
    parse_zip_simple_line(line).or_else(|| parse_zip_verbose_line(line))
}

pub fn parse_zip_simple_line(line: &str) -> Option<FileEntry> {
    let mut fields = line.split_whitespace();
    let size = fields.next()?.parse().ok()?;
    if !date_time(fields.next()?, fields.next()?) {
        return None;
    }
    zip_entry(line, 3, size)
}

pub fn parse_zip_verbose_line(line: &str) -> Option<FileEntry> {
    let fields: Vec<_> = line.split_whitespace().take(8).collect();
    if fields.len() < 8 || !fields[3].ends_with('%') || !date_time(fields[4], fields[5]) {
        return None;
    }
    fields[2].parse::<u64>().ok()?;
    zip_entry(line, 7, fields[0].parse().ok()?)
}

fn zip_entry(line: &str, index: usize, size: u64) -> Option<FileEntry> {
    let mut entry = parse_tar_simple_line(&line[field_offset(line, index)?..])?;
    entry.size = Some(size);
    Some(entry)
}

pub fn parse_7z_line(line: &str) -> Option<FileEntry> {
    let fields: Vec<_> = line.split_whitespace().take(6).collect();
    if fields.len() < 5
        || !date_time(fields[0], fields[1])
        || fields[2].len() != 5
        || !fields[2]
            .bytes()
            .zip(b"DRHSA")
            .all(|(b, expected)| b == b'.' || b == *expected)
    {
        return None;
    }
    let is_dir = fields[2].starts_with('D');
    let size = fields[3].parse().ok()?;
    // 7z pads a blank compressed column to the same name offset for solid archives.
    const NAME_COLUMN: usize = 53;
    let fourth = field_offset(line, 4)?;
    let packed = fourth < NAME_COLUMN && fields.len() >= 6 && fields[4].parse::<u64>().is_ok();
    let start = if packed {
        field_offset(line, 5)?
    } else {
        fourth
    };
    Some(FileEntry {
        path: normalize_path(&line[start..]),
        is_dir,
        size: (!is_dir).then_some(size),
    })
}

pub fn parse_rar_line(line: &str) -> Option<FileEntry> {
    let fields: Vec<_> = line.split_whitespace().take(8).collect();
    if fields.len() < 5 {
        return None;
    }
    let attr = fields[0];
    let windows = attr.len() == 7
        && attr
            .bytes()
            .zip(b"ICADSHR")
            .all(|(b, expected)| b == b'.' || b == *expected);
    if !windows && !unix_mode(attr) {
        return None;
    }
    let is_dir = attr.starts_with('d') || attr.contains('D');
    let size = fields[1].parse().ok()?;
    let verbose = fields[3].ends_with('%');
    let date = if verbose { 4 } else { 2 };
    if !date_time(fields[date], fields.get(date + 1)?) {
        return None;
    }
    let name = field_offset(line, if verbose { 7 } else { 4 })?;
    Some(FileEntry {
        path: normalize_path(&line[name..]),
        is_dir,
        size: (!is_dir).then_some(size),
    })
}

pub fn build_virtual_tree(entries: Vec<FileEntry>, _options: &TreeOptions) -> VirtualTree {
    VirtualTree {
        entries,
        root_name: ".".to_string(),
    }
}

pub fn normalize_path(path: &str) -> String {
    let mut normalized = path.replace('\\', "/");

    if matches!(
        normalized.as_bytes(),
        [b'a'..=b'z' | b'A'..=b'Z', b':', b'/', ..]
    ) {
        normalized.remove(1);
    }
    let path = normalized.strip_prefix("./").unwrap_or(&normalized);
    path.split('/')
        .filter(|part| !part.is_empty())
        .collect::<Vec<_>>()
        .join("/")
}
