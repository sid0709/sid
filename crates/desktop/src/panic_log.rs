//! What a panic, or an exit nobody asked for, leaves behind. Sid is started from the Finder or the
//! Dock, so what a panic says goes to a standard error that nobody reads, and the window is simply
//! gone. This writes the panic's message, where it was and the thread's call stack to `panic.log`
//! in Sid's data folder, one entry after the other, and lets the usual hook go on after it. A
//! process that exits without Sid having been asked to quit leaves the call stack of its exit, and
//! one that was asked leaves the line of the code that asked.
//!
//! The log holds what the panic said and the code it ran in: file names, line numbers and the
//! texts of the panic, which are Sid's own words and values, and nothing that a page or a person
//! typed is written on purpose.

use std::{
    backtrace::Backtrace,
    fmt::Display,
    fs::{self, OpenOptions},
    io::Write,
    panic::{self, Location},
    path::{Path, PathBuf},
    sync::OnceLock,
    time::{SystemTime, UNIX_EPOCH},
};

/// How big the log may grow before it starts again, so that a loop of panics cannot fill a disk.
const LIMIT: u64 = 512 * 1024;

/// Where the log is, for the exit handler, which is given nothing to go by.
static LOG: OnceLock<PathBuf> = OnceLock::new();
/// Where Sid was first asked to quit, by the person or by itself: the exit that follows is no
/// surprise.
static ASKED: OnceLock<&'static Location<'static>> = OnceLock::new();

/// Starts keeping `panic.log` in `folder` for every panic of this run, and for an exit that Sid
/// was not asked for.
pub(crate) fn install(folder: &Path) {
    let path = folder.join("panic.log");
    if fs::metadata(&path).is_ok_and(|log| log.len() > LIMIT) {
        let _ = fs::remove_file(&path);
    }
    let _ = LOG.set(path.clone());
    let usual = panic::take_hook();
    panic::set_hook(Box::new(move |info| {
        let thread = std::thread::current();
        record(&path, thread.name().unwrap_or("unnamed"), info);
        usual(info);
    }));
    #[cfg(unix)]
    // SAFETY: `atexit` is given a function that touches statics and a file only, and that does
    // not unwind.
    unsafe {
        atexit(note_exit);
    }
}

/// Says that Sid is quitting because it was asked to: the person, a closed last window, or the
/// system. An exit without this is written to the log with its call stack, and one with it, with
/// the line of the code that asked.
#[track_caller]
pub(crate) fn quitting() {
    let _ = ASKED.set(Location::caller());
}

#[cfg(unix)]
unsafe extern "C" {
    fn atexit(callback: extern "C" fn()) -> i32;
}

/// Runs as the process exits, on the thread that exits it: the call stack tells who did.
#[cfg(unix)]
extern "C" fn note_exit() {
    if let Some(path) = LOG.get() {
        note_exit_of(path, ASKED.get().copied());
    }
}

/// An entry for the exit of the process: the call stack of one that nobody asked Sid for, and the
/// place that asked, in one line, for one that somebody did.
fn note_exit_of(path: &Path, asked: Option<&Location<'_>>) {
    match asked {
        Some(place) => append(path, &format!("[{}] quit asked at {place}\n", seconds())),
        None => {
            let thread = std::thread::current();
            record(
                path,
                thread.name().unwrap_or("unnamed"),
                &"the process exits, and Sid was not asked to quit",
            );
        }
    }
}

/// Adds one entry to the log at `path`: when it was, the thread, what the panic said and the call
/// stack.
fn record(path: &Path, thread: &str, what: &dyn Display) {
    let entry = format!(
        "[{}] thread '{thread}' {what}\n{}\n\n",
        seconds(),
        Backtrace::force_capture(),
    );
    append(path, &entry);
}

/// The seconds since the epoch, as entries are dated.
fn seconds() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |since| since.as_secs())
}

/// Adds `entry` to the end of the log at `path`.
fn append(path: &Path, entry: &str) {
    if let Ok(mut log) = OpenOptions::new().create(true).append(true).open(path) {
        let _ = log.write_all(entry.as_bytes());
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn folder(name: &str) -> PathBuf {
        let folder =
            std::env::temp_dir().join(format!("sid-panic-log-{name}-{}", std::process::id()));
        fs::create_dir_all(&folder).unwrap();
        folder
    }

    #[test]
    fn a_panic_is_written_to_the_log_with_its_thread_and_its_stack() {
        let folder = folder("panic");
        let path = folder.join("panic.log");
        record(&path, "main", &"the right click went wrong");
        record(&path, "worker", &"another one");
        let log = fs::read_to_string(&path).unwrap();
        assert!(
            log.contains("thread 'main' the right click went wrong"),
            "{log}"
        );
        assert!(log.contains("thread 'worker' another one"), "{log}");
        assert!(log.contains("panic_log"), "the stack names the code: {log}");
        let _ = fs::remove_dir_all(&folder);
    }

    #[test]
    fn an_exit_nobody_asked_for_leaves_its_stack_and_one_that_was_asked_leaves_its_line() {
        let folder = folder("exit");
        let path = folder.join("panic.log");
        note_exit_of(&path, Some(Location::caller()));
        let log = fs::read_to_string(&path).unwrap();
        assert!(log.contains("quit asked at"), "{log}");
        assert!(
            log.contains("panic_log.rs"),
            "the line names the file: {log}"
        );
        assert!(!log.contains("stack backtrace"), "no stack for it: {log}");
        let _ = fs::remove_file(&path);
        note_exit_of(&path, None);
        let log = fs::read_to_string(&path).unwrap();
        assert!(log.contains("Sid was not asked to quit"), "{log}");
        let _ = fs::remove_dir_all(&folder);
    }
}
