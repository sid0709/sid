//! The programs macOS comes with that open documents: `textutil`, shut in so that it reads the one document it is given and
//! reaches no network, and Quick Look, which shuts itself in. Each has an end in time, works in a folder of its own, and
//! leaves nothing.

use std::{
    ffi::OsStr,
    path::{Path, PathBuf},
    process::{Command, Stdio},
    sync::atomic::{AtomicBool, Ordering},
    thread,
    time::{Duration, Instant},
};

/// How long a program is given for one document.
const WAIT: Duration = Duration::from_secs(60);
/// How often it is looked whether the program is done.
const LOOK: Duration = Duration::from_millis(15);

/// What `textutil` may do: nothing over a network, nothing with the files of the people who use this computer, and write
/// into its own folder alone. The rules that come later win.
const SHUT_IN: &str = r#"(version 1)
(allow default)
(deny network*)
(deny process-fork)
(deny file-read* (subpath "/Users") (subpath "/Volumes") (subpath "/private/tmp") (subpath "/private/var/folders"))
(deny file-write*)
(allow file-read* (subpath (param "FOLDER")))
(allow file-write* (subpath (param "FOLDER")) (literal "/dev/null"))"#;

/// A folder for one piece of work, with a copy of the document it is on. It goes with this value, and so do the copy and
/// whatever a program left there.
pub(super) struct Bench {
    folder: tempfile::TempDir,
    /// The copy, under a name no program mistakes for one of its options.
    pub(super) document: PathBuf,
}

impl Bench {
    /// `end` is the end of the copy's name, by which a program knows the kind.
    pub(super) fn with(document: &Path, end: &str) -> Result<Self, String> {
        let bench = Self::empty(end)?;
        std::fs::copy(document, &bench.document)
            .map_err(|error| format!("The document could not be read: {error}"))?;
        Ok(bench)
    }

    /// With a document to be written at its place.
    pub(super) fn empty(end: &str) -> Result<Self, String> {
        let folder = tempfile::Builder::new().prefix("sid-document-").tempdir();
        let folder = folder.map_err(|error| format!("There is no folder to work in: {error}"))?;
        let document = folder.path().join(format!("document.{end}"));
        Ok(Self { folder, document })
    }

    pub(super) fn place(&self, name: &str) -> PathBuf {
        self.folder.path().join(name)
    }

    /// Runs `textutil` on the document, whose kind `kind` is as `textutil` calls it, and gives what it wrote as a file of
    /// the kind `to`.
    pub(super) fn textutil(
        &self,
        kind: &str,
        to: &str,
        stopped: &AtomicBool,
    ) -> Result<PathBuf, String> {
        let out = self.place(&format!("written.{to}"));
        // The folder as the system knows it: `/var` is a link, and the rules go by where a file really is.
        let folder = self
            .folder
            .path()
            .canonicalize()
            .map_err(|error| error.to_string())?;
        let mut command = Command::new("/usr/bin/sandbox-exec");
        let mut told = std::ffi::OsString::from("FOLDER=");
        told.push(&folder);
        command
            .arg("-D")
            .arg(told)
            .args(["-p", SHUT_IN, "/usr/bin/textutil"]);
        command.args([
            "-convert",
            to,
            "-format",
            kind,
            "-inputencoding",
            "UTF-8",
            "-encoding",
            "UTF-8",
        ]);
        if kind == "html" {
            // It takes a pixel of a page for a point, so that words come out a third too large.
            command.args(["-textsizemultiplier", "0.75"]);
        }
        command.arg("-output").arg(&out).arg(&self.document);
        command.env("TMPDIR", &folder);
        run(command, "The program that opens documents", WAIT, stopped)?;
        Ok(out).filter_file("The document could not be converted: it is broken, or of a kind this computer does not open.")
    }

    /// The document as Quick Look shows it: the page it makes of it, in the folder that also holds the page's pictures.
    pub(super) fn preview(&self, stopped: &AtomicBool) -> Result<PathBuf, String> {
        self.quick_look(["-p".as_ref()], stopped)?;
        let shown = self.place(&format!("{}.qlpreview", self.name()));
        Ok(shown.join("Preview.html")).filter_file("This computer does not show such a document.")
    }

    /// A picture of the document as Quick Look shows it, its longer side this many pixels.
    pub(super) fn look(&self, side: usize, stopped: &AtomicBool) -> Result<PathBuf, String> {
        self.quick_look(
            ["-t".as_ref(), "-s".as_ref(), side.to_string().as_ref()],
            stopped,
        )?;
        Ok(self.place(&format!("{}.png", self.name())))
            .filter_file("This computer does not show such a document.")
    }

    fn quick_look<const N: usize>(
        &self,
        how: [&OsStr; N],
        stopped: &AtomicBool,
    ) -> Result<(), String> {
        let mut command = Command::new("/usr/bin/qlmanage");
        command
            .args(how)
            .arg("-o")
            .arg(self.folder.path())
            .arg(&self.document);
        run(command, "The program that shows documents", WAIT, stopped)
    }

    fn name(&self) -> String {
        self.document
            .file_name()
            .unwrap_or_default()
            .to_string_lossy()
            .into_owned()
    }
}

/// A result that is only one when the file it names was written.
trait FilterFile {
    fn filter_file(self, else_say: &str) -> Self;
}

impl FilterFile for Result<PathBuf, String> {
    fn filter_file(self, else_say: &str) -> Self {
        self.and_then(|file| {
            if file.is_file() {
                Ok(file)
            } else {
                Err(else_say.to_owned())
            }
        })
    }
}

/// Runs a program to its end, which is no later than `wait` from now, nor after the run is stopped. What it says is not
/// kept: its work is the file it writes.
fn run(
    mut command: Command,
    called: &str,
    wait: Duration,
    stopped: &AtomicBool,
) -> Result<(), String> {
    let quiet = command
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null());
    let mut program = quiet
        .spawn()
        .map_err(|error| format!("{called} could not be started: {error}"))?;
    let end = Instant::now() + wait;
    let why = loop {
        match program.try_wait() {
            Ok(Some(status)) if status.success() => return Ok(()),
            Ok(Some(_)) => return Err(format!("{called} could not open this one.")),
            Err(error) => break format!("{called} was lost: {error}"),
            Ok(None) if stopped.load(Ordering::Relaxed) => break "It was stopped.".to_owned(),
            Ok(None) if Instant::now() >= end => {
                break format!(
                    "{called} did not come to an end in {} seconds.",
                    wait.as_secs()
                );
            }
            Ok(None) => thread::sleep(LOOK),
        }
    };
    let _ = program.kill();
    let _ = program.wait();
    Err(why)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_program_that_hangs_is_ended_in_time_and_one_is_ended_when_the_run_stops() {
        let sleeping = || {
            let mut command = Command::new("/bin/sleep");
            command.arg("30");
            command
        };
        let begun = Instant::now();
        let late = run(
            sleeping(),
            "It",
            Duration::from_millis(200),
            &AtomicBool::new(false),
        );
        assert_eq!(late.unwrap_err(), "It did not come to an end in 0 seconds.");
        let stopped = run(sleeping(), "It", WAIT, &AtomicBool::new(true));
        assert_eq!(stopped.unwrap_err(), "It was stopped.");
        assert!(begun.elapsed() < Duration::from_secs(5));
        let none = run(
            Command::new("/no/such/program"),
            "It",
            WAIT,
            &AtomicBool::new(false),
        );
        assert!(none.unwrap_err().starts_with("It could not be started"));
    }

    #[test]
    fn textutil_reads_nothing_outside_its_folder_and_leaves_nothing_behind() {
        let folder = tempfile::tempdir().unwrap();
        let outside = folder.path().join("outside.rtf");
        std::fs::write(&outside, "{\\rtf1 private words}").unwrap();
        let bench = Bench::with(&outside, "rtf").unwrap();
        let still = AtomicBool::new(false);
        let page = bench.textutil("rtf", "html", &still).unwrap();
        assert!(
            std::fs::read_to_string(page)
                .unwrap()
                .contains("private words")
        );
        // The same document, not copied into the folder it may read.
        let shut_out = Bench {
            folder: tempfile::tempdir().unwrap(),
            document: outside,
        };
        assert!(shut_out.textutil("rtf", "html", &still).is_err());
        let place = bench.folder.path().to_owned();
        drop(bench);
        assert!(!place.exists());
    }
}
