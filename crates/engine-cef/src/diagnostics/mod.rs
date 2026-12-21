//! A short log for saying why something did not work in a run of Sid that nobody watched: what
//! the engine and the windows did and saw about the keyboard, Developer Tools, menus and the like.
//! It holds names, counts and states, never what a page or a person typed. The file is
//! `diagnostics.log` beside Chromium's `debug.log`. Each launch starts a new one and keeps those of
//! the last launches, Chromium's `debug.log` with them (`files.rs`), so the record of a run that
//! went wrong is still there after Sid is opened again. Each line says the local time and the
//! seconds since launch (`clock.rs`); the lines go to the standard error too.
//!
//! On the Mac the log also follows the windows, the native menus and the Spaces (`macos/`), which
//! is how a window that leaves every screen while Sid runs is seen, and a watchdog says when the
//! main thread stops answering, with its stack (`watchdog.rs`).

mod clock;
mod files;
#[cfg(target_os = "macos")]
mod macos;
mod watchdog;

pub(crate) use watchdog::pump;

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
/// When the log opened: the clock the parts that time things share.
static START: OnceLock<Instant> = OnceLock::new();

/// Opens the log in `directory` after keeping the logs of the last launches. Called once, on the
/// main thread, as the runtime starts, before Chromium opens its own `debug.log`.
pub(crate) fn init(directory: &Path) {
    START.get_or_init(Instant::now);
    clock::refresh();
    files::rotate(directory, "diagnostics", KEEP);
    files::rotate(directory, "debug", KEEP_ENGINE);
    let _ = LOG.set(Mutex::new(Log::open(directory, MAX_BYTES)));
    #[cfg(target_os = "macos")]
    macos::install();
    watchdog::start();
}

/// Milliseconds since the log opened.
pub(crate) fn uptime_ms() -> u64 {
    let since = START.get_or_init(Instant::now).elapsed();
    u64::try_from(since.as_millis()).unwrap_or(u64::MAX)
}

/// On the main thread after each run of the engine's work (`Runtime::run`): on the Mac, a look at
/// the windows every few seconds.
pub(crate) fn tick() {
    #[cfg(target_os = "macos")]
    macos::tick();
}

/// The local time as a file name may hold it, `2026-12-20 22.40.12`: a report's name.
pub fn report_time() -> String {
    let now = clock::now();
    format!("{} {}", now.date(), now.time()[..8].replace(':', "."))
}

/// The screens with their Spaces, the app and every window, one line each, as they stand: for a
/// report of a problem. On the main thread; empty where there is nothing to say.
pub fn window_snapshot() -> Vec<String> {
    #[cfg(target_os = "macos")]
    return macos::snapshot();
    #[cfg(not(target_os = "macos"))]
    Vec::new()
}

/// Brings back a window of Sid's that macOS took out of every Space, at once: the person clicked
/// Sid in the Dock (`host/macos/lost_windows.rs`). On the main thread; nothing off the Mac.
pub fn bring_back_lost_windows() {
    #[cfg(target_os = "macos")]
    macos::bring_back_now();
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
