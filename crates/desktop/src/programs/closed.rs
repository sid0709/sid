//! A program run closed in: in a process that reaches its Python, its folder and one of its own, and
//! nothing else of this Mac (`closed.sb`), with nothing of the app handed on to it.

use std::{
    ffi::OsString,
    fmt::Write as _,
    fs,
    io::{self, ErrorKind},
    os::unix::process::ExitStatusExt,
    path::{Path, PathBuf},
    process::{Command, ExitStatus},
    sync::atomic::Ordering,
    time::Instant,
};

use sid_harness::work::{End, Program, Ran};
use tempfile::TempDir;

use super::{
    opened,
    python::Python,
    room::Room,
    running::{self, Ended, Limits},
};

const RULES: &str = include_str!("closed.sb");
const START: &str = include_str!("start.py");
/// What `start.py` ends with after an error of the program that it told of.
const FAILED: i32 = 70;
/// The folder where matplotlib keeps its settings and its list of the fonts.
const CHARTS: &str = "matplotlib";

/// Runs the program with this Python, until it ends, its time is over or it is stopped.
pub(super) fn run(python: &Python, program: &Program<'_>) -> Result<Ran, String> {
    let place = Place::new(python, program).map_err(|error| error.to_string())?;
    if program.stopped.load(Ordering::Acquire) {
        return Ok(Ran {
            said: String::new(),
            end: End::Stopped,
        });
    }
    let limits = Limits {
        until: Instant::now().checked_add(program.wait),
        stopped: &program.stopped,
        room: Room::on_this_mac(&place.folder),
    };
    let ended = running::run(place.command(python), &limits);
    let (output, ended) = ended.map_err(|error| format!("Python could not be run: {error}"))?;
    let mut said = output.words();
    let (end, why) = match ended {
        Ended::ByItself(status) if status.success() => (End::Done, None),
        Ended::ByItself(status) => (End::Failed, told(status)),
        Ended::TimedOut => (End::TimedOut, None),
        Ended::Stopped => (End::Stopped, None),
        Ended::Overrun(why) => (End::Failed, Some(why)),
    };
    if let Some(why) = why {
        let line = if said.is_empty() || said.ends_with('\n') {
            ""
        } else {
            "\n"
        };
        let _ = write!(said, "{line}{why}");
    }
    Ok(Ran { said, end })
}

/// How it came to its end, when it did not say so itself.
fn told(status: ExitStatus) -> Option<String> {
    match (status.code(), status.signal()) {
        (Some(FAILED), _) => None,
        (Some(code), _) => Some(format!("It ended itself with exit status {code}.")),
        (None, Some(signal)) => Some(format!("The system ended it, by signal {signal}.")),
        (None, None) => None,
    }
}

/// Where a program runs: the folder it was given, and one of its own, which goes with this.
struct Place {
    folder: PathBuf,
    own: PathBuf,
    /// Removes it. It is there until all in it was opened.
    _own: TempDir,
}

impl Place {
    fn new(python: &Python, program: &Program<'_>) -> io::Result<Self> {
        let folder = program.folder.canonicalize()?;
        if !folder.is_dir() {
            return Err(io::Error::new(
                ErrorKind::NotADirectory,
                "It has no folder to run in.",
            ));
        }
        let made = tempfile::Builder::new().prefix("sid-python-").tempdir()?;
        let own = made.path().canonicalize()?;
        fs::write(own.join("start.py"), START)?;
        fs::write(own.join("program.py"), program.source)?;
        fs::create_dir(own.join("home"))?;
        fs::create_dir(own.join(CHARTS))?;
        for (name, bytes) in &python.kept {
            fs::write(own.join(CHARTS).join(name), bytes)?;
        }
        Ok(Self {
            folder,
            own,
            _own: made,
        })
    }

    /// The process it runs in, not started yet.
    fn command(&self, python: &Python) -> Command {
        let mut rules = Rules::new(&self.folder, &self.own);
        for read in &python.reads {
            let place = rules.name(read);
            rules.add(&format!(
                "(allow file-read* file-test-existence file-map-executable (subpath {place}))\n\
                 (allow file-read-metadata file-test-existence (path-ancestors {place}))"
            ));
        }
        for start in &python.starts {
            let place = rules.name(start);
            rules.add(&format!("(allow process-exec (literal {place}))"));
        }
        let mut command = rules.command();
        let home = self.own.join("home");
        command
            .arg(&python.program)
            // Isolated: no module comes from the folder it runs in or from where the environment
            // says. No compiled files are left, letters are UTF-8, and what is printed is passed
            // on at once, so that it comes in its order and none of it is lost with the process.
            .args(["-I", "-B", "-u", "-X", "utf8"])
            .arg(self.own.join("start.py"))
            .arg(self.own.join("program.py"))
            .arg(python.own_packages.as_deref().unwrap_or(Path::new("")))
            .current_dir(&self.folder)
            .env_clear()
            .env("PATH", "/usr/bin:/bin")
            .env("LANG", "en_US.UTF-8")
            .env("HOME", &home)
            .env("TMPDIR", &home)
            // Charts are drawn to files, never in a window.
            .env("MPLBACKEND", "Agg")
            .env("MPLCONFIGDIR", self.own.join(CHARTS));
        command
    }
}

impl Drop for Place {
    fn drop(&mut self) {
        opened::open(&self.folder);
        opened::open(&self.own);
    }
}

/// The rules of `closed.sb` with the places on this Mac. A place is handed over beside the rules and
/// not written into them: whatever is in the name of a folder, it is no rule.
struct Rules {
    text: String,
    places: Vec<OsString>,
}

impl Rules {
    fn new(folder: &Path, own: &Path) -> Self {
        let mut rules = Self {
            text: RULES.to_owned(),
            places: Vec::new(),
        };
        rules.place("FOLDER", folder);
        rules.place("OWN", own);
        rules
    }

    fn place(&mut self, name: &str, path: &Path) {
        let mut place = OsString::from(format!("{name}="));
        place.push(path);
        self.places.push(place);
    }

    /// The name a place has in the rules.
    fn name(&mut self, path: &Path) -> String {
        let name = format!("PLACE{}", self.places.len());
        self.place(&name, path);
        format!("(param \"{name}\")")
    }

    fn add(&mut self, rule: &str) {
        self.text.push_str(rule);
        self.text.push('\n');
    }

    fn command(self) -> Command {
        let mut command = Command::new("/usr/bin/sandbox-exec");
        for place in self.places {
            command.arg("-D").arg(place);
        }
        command.arg("-p").arg(self.text);
        command
    }
}

#[cfg(test)]
mod tests;
