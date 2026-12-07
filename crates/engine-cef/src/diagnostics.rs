//! A short log for saying why something did not work in a run of Sid that nobody watched: what
//! the engine and the window did and saw about the keyboard, Developer Tools and the like. It
//! holds names, counts and states, never what a page or a person typed. The file is
//! `diagnostics.log` beside Chromium's `debug.log` and is made anew at each launch; the lines go
//! to the standard error too.

use std::{
    fs::File,
    io::Write,
    path::Path,
    sync::{Mutex, OnceLock},
    time::Instant,
};

/// Lines kept in one launch; the rest are counted and dropped.
const LIMIT: usize = 600;
/// The longest a line is kept.
const WIDTH: usize = 520;

struct Log {
    file: Option<File>,
    lines: usize,
    start: Instant,
}

static LOG: OnceLock<Mutex<Log>> = OnceLock::new();

/// Opens the log in `directory`, empty. Called once, as the runtime starts.
pub(crate) fn init(directory: &Path) {
    let file = File::create(directory.join("diagnostics.log")).ok();
    let _ = LOG.set(Mutex::new(Log {
        file,
        lines: 0,
        start: Instant::now(),
    }));
}

/// One line about `area` (`devtools`, `find`), with the seconds since launch.
pub fn line(area: &str, text: &str) {
    let Some(log) = LOG.get() else {
        eprintln!("Sid: {area}: {}", clean(text));
        return;
    };
    let Ok(mut log) = log.lock() else {
        return;
    };
    log.lines += 1;
    if log.lines > LIMIT {
        return;
    }
    let text = if log.lines == LIMIT {
        "(the log is full; the rest is dropped)".to_owned()
    } else {
        clean(text)
    };
    let line = format!("{:8.3} {area}: {text}", log.start.elapsed().as_secs_f64());
    eprintln!("Sid: {line}");
    if let Some(file) = &mut log.file {
        let _ = writeln!(file, "{line}");
        let _ = file.flush();
    }
}

/// A line on one row, short enough to read.
fn clean(text: &str) -> String {
    let flat: String = text
        .chars()
        .map(|c| if c.is_control() { ' ' } else { c })
        .collect();
    let flat = flat.trim();
    match flat.char_indices().nth(WIDTH) {
        Some((end, _)) => format!("{}...", &flat[..end]),
        None => flat.to_owned(),
    }
}

#[cfg(test)]
mod tests {
    use super::{WIDTH, clean};

    #[test]
    fn a_line_is_one_short_row() {
        assert_eq!(clean("  two\nlines\tand tabs  "), "two lines and tabs");
        let long = "x".repeat(WIDTH * 2);
        let cut = clean(&long);
        assert_eq!(cut.chars().count(), WIDTH + 3);
        assert!(cut.ends_with("..."));
        // A cut falls between characters, never inside one.
        let wide = "한".repeat(WIDTH * 2);
        assert!(clean(&wide).starts_with('한'));
        assert_eq!(clean(&wide).chars().count(), WIDTH + 3);
    }
}
