use std::error::Error;
use std::io::{self, ErrorKind};

pub fn bytes_to_human_readable(bytes: u64) -> String {
    if bytes < 1024 {
        return format!("{bytes} B");
    }
    const UNITS: [&str; 7] = ["B", "KB", "MB", "GB", "TB", "PB", "EB"];
    let unit = bytes.ilog2() / 10;
    let scale = 1u128 << (unit * 10);
    let scaled = u128::from(bytes) * 10;
    let mut tenths = scaled / scale;
    // Preserve the formatter's ties-to-even rounding without converting large sizes to floats.
    let remainder = scaled % scale;
    if remainder > scale / 2 || (remainder == scale / 2 && tenths & 1 == 1) {
        tenths += 1;
    }
    format!("{}.{} {}", tenths / 10, tenths % 10, UNITS[unit as usize])
}

pub fn is_broken_pipe_error(err: &io::Error) -> bool {
    let mut current: &(dyn Error + 'static) = err;
    loop {
        if let Some(io_err) = current.downcast_ref::<io::Error>() {
            if io_err.kind() == ErrorKind::BrokenPipe {
                return true;
            }
            if let Some(inner) = io_err.get_ref() {
                current = inner;
                continue;
            }
        }
        let Some(source) = current.source() else {
            return false;
        };
        current = source;
    }
}
