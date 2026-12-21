//! A short log for saying why something did not work in a run of Sid that nobody watched: what
//! the engine and the windows did and saw about the keyboard, Developer Tools, menus and the like.
//! It holds names, counts and states, never what a page or a person typed. The file is
//! `diagnostics.log` beside Chromium's `debug.log`. Each launch starts a new one and keeps those of
//! the last launches, Chromium's `debug.log` with them (`files.rs`), so the record of a run that
//! went wrong is still there after Sid is opened again. Each line says the local time and the
//! seconds since launch (`clock.rs`); the lines go to the standard error too.

mod clock;
mod files;

use std::{
    fs::File,
    io::Write,
    path::{Path, PathBuf},
    sync::{Mutex, OnceLock},
    time::Instant,
};

/// The logs of the launches before this one that are kept: `diagnostics.1.log` is the last.
const KEEP: usize = 5;
/// Chromium's `debug.log` of the launches before, kept the same way: they are larger.
const KEEP_ENGINE: usize = 3;
/// A log that grows past this starts again, the part before kept as `diagnostics.1.log`.
const MAX_BYTES: u64 = 4 * 1024 * 1024;
/// The longest a line is kept.
const WIDTH: usize = 520;

struct Log {
    directory: PathBuf,
    file: Option<File>,
    bytes: u64,
    limit: u64,
    start: Instant,
    /// The local day of the last line, so that a new day is said once.
    day: Option<clock::Day>,
}

static LOG: OnceLock<Mutex<Log>> = OnceLock::new();

/// Opens the log in `directory` after keeping the logs of the last launches. Called once, on the
/// main thread, as the runtime starts, before Chromium opens its own `debug.log`.
pub(crate) fn init(directory: &Path) {
    clock::refresh();
    files::rotate(directory, "diagnostics", KEEP);
    files::rotate(directory, "debug", KEEP_ENGINE);
    let _ = LOG.set(Mutex::new(Log::open(directory, MAX_BYTES)));
}

/// One line about `area` (`devtools`, `window`), with the local time and the seconds since launch.
pub fn line(area: &str, text: &str) {
    let Some(log) = LOG.get() else {
        eprintln!("Sid: {area}: {}", clean(text));
        return;
    };
    let Ok(mut log) = log.lock() else {
        return;
    };
    log.write(area, &clean(text));
}

impl Log {
    fn open(directory: &Path, limit: u64) -> Self {
        let mut log = Self {
            directory: directory.to_owned(),
            file: None,
            bytes: 0,
            limit,
            start: Instant::now(),
            day: None,
        };
        log.start_file(false);
        log
    }

    /// A new `diagnostics.log`, with a first line that says which Sid wrote it and when.
    fn start_file(&mut self, continued: bool) {
        self.file = File::create(files::path(&self.directory, "diagnostics", 0)).ok();
        self.bytes = 0;
        let now = clock::now();
        self.day = Some(now.day);
        let header = format!(
            "Sid {} diagnostics, process {}, {} {} local time ({}){}",
            env!("CARGO_PKG_VERSION"),
            std::process::id(),
            now.date(),
            now.time(),
            now.zone(),
            if continued {
                ", continued from diagnostics.1.log"
            } else {
                ""
            }
        );
        self.put(&header);
    }

    fn write(&mut self, area: &str, text: &str) {
        if self.bytes > self.limit {
            self.file = None;
            files::rotate(&self.directory, "diagnostics", KEEP);
            self.start_file(true);
        }
        let now = clock::now();
        let elapsed = self.start.elapsed().as_secs_f64();
        if self.day != Some(now.day) {
            self.day = Some(now.day);
            self.put(&format!(
                "{} {elapsed:+.3} date: {}",
                now.time(),
                now.date()
            ));
        }
        let line = format!("{} {elapsed:+.3} {area}: {text}", now.time());
        eprintln!("Sid: {line}");
        self.put(&line);
    }

    fn put(&mut self, line: &str) {
        if let Some(file) = &mut self.file
            && writeln!(file, "{line}").is_ok()
        {
            self.bytes += line.len() as u64 + 1;
        }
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
mod tests;
