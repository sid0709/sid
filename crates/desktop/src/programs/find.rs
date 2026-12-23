//! Which Python runs the programs: of those on this Mac the best that is proven to run them closed in.

use std::{
    cmp::Reverse,
    env, fs,
    path::{Path, PathBuf},
    process::Command,
    sync::{
        Arc, Mutex, PoisonError,
        atomic::{AtomicBool, AtomicUsize, Ordering},
    },
    thread,
    time::{Duration, Instant},
};

use sid_harness::work::{End, Program};

use super::{
    closed, places,
    python::{self, Python, Said},
    room::Room,
    running::{self, Ended, Limits},
};

const ASK: &str = include_str!("ask.py");
const PROOF: &str = include_str!("proof.py");
const TRY: &str = include_str!("try.py");

/// How long a Python may take to say what it is.
const TO_ANSWER: Duration = Duration::from_secs(10);
/// How long the packages may take to be imported, all of them, for the first time on a Mac.
const TO_IMPORT: Duration = Duration::from_secs(90);
/// How many Pythons are asked at the same time.
const AT_ONCE: usize = 4;

/// Looks for it and tells it, twice: as soon as one is known that runs programs closed in, and again
/// when its packages were tried there, with those that work.
pub(super) fn look(tell: &dyn Fn(Option<Python>)) {
    let home = env::home_dir();
    let mut found = asked(&places::pythons(&tools(), home.as_deref()), home.as_deref());
    found.sort_by_key(|python| Reverse(python.worth()));
    let best = found.into_iter().find(|python| match closes_in(python) {
        Ok(()) => true,
        Err(why) => {
            eprintln!(
                "SID: {} runs no programs here: {why}",
                python.program.display()
            );
            false
        }
    });
    tell(best.clone());
    if let Some(tried) = best.and_then(tried) {
        tell(Some(tried));
    }
}

/// The folders of Apple's developer tools: the one in use, and those where they are put.
fn tools() -> Vec<PathBuf> {
    let mut select = Command::new("/usr/bin/xcode-select");
    select.arg("-p");
    let mut all: Vec<PathBuf> = answer(select)
        .map(|said| PathBuf::from(said.trim_end()))
        .into_iter()
        .collect();
    for known in [
        "/Library/Developer/CommandLineTools",
        "/Applications/Xcode.app/Contents/Developer",
    ] {
        if !all.contains(&PathBuf::from(known)) {
            all.push(known.into());
        }
    }
    all
}

/// What each of these says of itself; one that does not answer as a Python would is left out.
fn asked(pythons: &[PathBuf], home: Option<&Path>) -> Vec<Python> {
    let (next, all) = (AtomicUsize::new(0), Mutex::new(Vec::new()));
    let ask = || {
        while let Some(program) = pythons.get(next.fetch_add(1, Ordering::Relaxed)) {
            let mut command = Command::new(program);
            command
                .args(["-I", "-B", "-X", "utf8", "-c", ASK])
                .args(python::wanted())
                .current_dir("/")
                .env_clear()
                .env("PATH", "/usr/bin:/bin")
                // Where its folder for the packages of this person is.
                .envs(home.map(|home| ("HOME", home)));
            let said = answer(command);
            let said =
                said.and_then(|said| serde_json::from_str::<Said>(said.lines().last()?).ok());
            if let Some(python) = said.and_then(|said| Python::new(program.clone(), said)) {
                all.lock()
                    .unwrap_or_else(PoisonError::into_inner)
                    .push(python);
            }
        }
    };
    thread::scope(|scope| {
        for _ in 0..AT_ONCE.min(pythons.len()) {
            scope.spawn(ask);
        }
    });
    all.into_inner().unwrap_or_else(PoisonError::into_inner)
}

/// What a command prints, when it ends well and in time.
fn answer(command: Command) -> Option<String> {
    let limits = Limits {
        until: Some(Instant::now() + TO_ANSWER),
        stopped: &AtomicBool::new(false),
        room: Room::on_this_mac(Path::new("/")),
    };
    match running::run(command, &limits).ok()? {
        (output, Ended::ByItself(status)) if status.success() => Some(output.words()),
        _ => None,
    }
}

/// Whether a program of this Python is closed in: tried on this Mac each time the app looks for one,
/// for a system on which the rules hold nothing back would let every program out.
fn closes_in(python: &Python) -> Result<(), String> {
    let outside = tempfile::tempdir().map_err(|error| error.to_string())?;
    let probe = outside.path().join("outside.txt");
    fs::write(&probe, "outside").map_err(|error| error.to_string())?;
    let source = PROOF.replace("OUTSIDE", &quoted(&probe.to_string_lossy()));
    let (said, _) = ran(python, &source, TO_ANSWER)?;
    match said.as_str() {
        "closed in\n" => Ok(()),
        said => Err(said.to_owned()),
    }
}

/// The Python with those of its packages that work in a closed-in process, and with what they keep;
/// none when that could not be found out.
pub(super) fn tried(python: Python) -> Option<Python> {
    let modules: Vec<String> = python
        .packages
        .iter()
        .map(|package| quoted(package.module))
        .collect();
    let source = TRY.replace("MODULES", &format!("[{}]", modules.join(", ")));
    let (said, kept) = ran(&python, &source, TO_IMPORT).ok()?;
    let mut python = python;
    python
        .packages
        .retain(|package| works(&said, package.module));
    python.kept = kept;
    Some(python)
}

/// Whether a module works, by what the trial printed. One that brought the trial to its end does not;
/// one the trial did not come to is taken to.
fn works(said: &str, module: &str) -> bool {
    let line = said
        .lines()
        .find_map(|line| line.strip_prefix(module)?.strip_prefix(' '));
    line.is_none_or(|line| line == "works")
}

/// Runs a program of the app's own closed in, in a folder that goes after: what it printed, and the
/// files it left there.
fn ran(
    python: &Python,
    source: &str,
    wait: Duration,
) -> Result<(String, Vec<(PathBuf, Vec<u8>)>), String> {
    let folder = tempfile::tempdir().map_err(|error| error.to_string())?;
    let program = Program {
        source,
        folder: folder.path(),
        wait,
        stopped: Arc::default(),
    };
    let ran = closed::run(python, &program)?;
    if ran.end == End::Failed {
        return Err(ran.said);
    }
    let files = fs::read_dir(folder.path()).into_iter().flatten().flatten();
    let left = files
        .filter_map(|file| Some((PathBuf::from(file.file_name()), fs::read(file.path()).ok()?)))
        .collect();
    Ok((ran.said, left))
}

/// A text as a program writes it down.
fn quoted(text: &str) -> String {
    serde_json::Value::from(text).to_string()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_module_works_when_the_trial_says_so_or_did_not_come_to_it() {
        let said =
            "numpy works\ndocx fails ImportError\nFontManager is built\nscipy.stats works\nscipy ";
        assert!(works(said, "numpy") && works(said, "scipy.stats") && works(said, "never.tried"));
        assert!(
            !works(said, "docx") && !works(said, "scipy"),
            "the last one ended the trial"
        );
    }

    #[test]
    fn what_is_no_python_is_left_out() {
        let folder = tempfile::tempdir().unwrap();
        let script = |name: &str, does: &str| {
            use std::os::unix::fs::PermissionsExt;
            let path = folder.path().join(name);
            fs::write(&path, format!("#!/bin/sh\n{does}\n")).unwrap();
            fs::set_permissions(&path, fs::Permissions::from_mode(0o755)).unwrap();
            path
        };
        let good = r#"echo 'a word before'; echo '{"version": [3, 12, 1], "base": "/", "folders": [], "own": null, "packages": {"pandas": "2.2"}}'"#;
        let all = [
            script("fails", &format!("{good}; exit 3")),
            script("talks", "echo Python 2.7"),
            script("old", &good.replace("12", "7")),
            script("good", good),
            folder.path().join("not there"),
        ];
        let found = asked(&all, None);
        let programs: Vec<_> = found.iter().map(|python| python.program.clone()).collect();
        assert_eq!(programs, [folder.path().join("good")]);
        assert_eq!(
            found[0].told(),
            "Python 3.12.1 with its standard library and pandas 2.2"
        );
    }

    /// On a Mac with a Python one is found that runs programs closed in: the best of them, told at once and again when its
    /// packages were tried there.
    #[test]
    fn a_python_of_this_mac_is_told_and_told_again_with_the_packages_that_work() {
        let home = env::home_dir();
        let there = asked(&places::pythons(&tools(), home.as_deref()), home.as_deref());
        let told = Mutex::new(Vec::new());
        look(&|python| told.lock().unwrap().push(python));
        let told = told.into_inner().unwrap();
        if there.is_empty() {
            assert!(matches!(told[..], [None]));
            return;
        }
        let [Some(first), Some(tried)] = &told[..] else {
            panic!("{told:?}");
        };
        let best = there.iter().map(Python::worth).max();
        assert_eq!(
            (Some(first.worth()), &tried.program),
            (best, &first.program)
        );
        let named = |python: &Python| -> Vec<_> {
            python
                .packages
                .iter()
                .map(|package| package.module)
                .collect()
        };
        let (all, work) = (named(first), named(tried));
        assert!(work.iter().all(|module| all.contains(module)), "{work:?}");
    }

    /// What the trial of the packages prints and leaves is told, and one that broke off is no answer.
    #[test]
    fn a_trial_tells_what_it_printed_and_what_it_left() {
        let Some(python) = crate::programs::known::python() else {
            return;
        };
        let source = "open('fonts.json', 'w').write('kept')\nprint('done')";
        let (said, left) = ran(&python, source, TO_IMPORT).unwrap();
        assert_eq!(said, "done\n");
        assert_eq!(left, [(PathBuf::from("fonts.json"), b"kept".to_vec())]);
        let failed = ran(&python, "raise ValueError('no such module')", TO_IMPORT);
        assert!(failed.unwrap_err().contains("no such module"));
    }

    #[test]
    fn apples_tools_are_looked_into_where_they_are_put() {
        let tools = tools();
        assert!(
            tools.len() >= 2 && tools.iter().all(|folder| folder.is_absolute()),
            "{tools:?}"
        );
    }
}
