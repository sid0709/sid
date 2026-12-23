//! Real programs, run closed in by the Python this Mac's programs run with. On a Mac without one there is nothing to try.

use std::{
    os::unix::fs::PermissionsExt,
    sync::{Arc, atomic::AtomicBool},
    thread,
    time::Duration,
};

use super::*;
use crate::programs::{find, known};

mod reach;

/// Longer than any of these programs takes on a Mac that has much else to do.
const LONG: Duration = Duration::from_secs(60);

fn python() -> Option<Arc<Python>> {
    let python = known::python();
    if python.is_none() {
        eprintln!("This Mac has no Python that runs programs: nothing was tried.");
    }
    python
}

/// A folder that programs run in.
struct Desk {
    folder: TempDir,
    stopped: Arc<AtomicBool>,
}

impl Desk {
    fn new() -> Self {
        Self {
            folder: tempfile::tempdir().unwrap(),
            stopped: Arc::default(),
        }
    }

    fn runs_for(&self, python: &Python, source: &str, wait: Duration) -> Ran {
        let program = Program {
            source,
            folder: self.folder.path(),
            wait,
            stopped: self.stopped.clone(),
        };
        run(python, &program).expect("it is run")
    }

    fn runs(&self, python: &Python, source: &str) -> Ran {
        self.runs_for(python, source, LONG)
    }

    /// What it prints when it runs to its end.
    fn prints(&self, python: &Python, source: &str) -> String {
        let ran = self.runs(python, source);
        assert_eq!(ran.end, End::Done, "{}", ran.said);
        ran.said
    }

    fn path(&self, name: &str) -> PathBuf {
        self.folder.path().join(name)
    }

    fn write(&self, name: &str, words: &str) {
        fs::write(self.path(name), words).unwrap();
    }

    fn read(&self, name: &str) -> String {
        fs::read_to_string(self.path(name)).unwrap()
    }

    fn names(&self) -> Vec<String> {
        let entries = fs::read_dir(self.folder.path()).unwrap().flatten();
        let mut names: Vec<String> = entries
            .map(|entry| entry.file_name().into_string().unwrap())
            .collect();
        names.sort();
        names
    }
}

fn is_there(process: &str) -> bool {
    let process = process.trim().parse().expect("a process's number");
    // SAFETY: the call takes numbers, and signal 0 is none: it only asks.
    unsafe { libc::kill(process, 0) == 0 }
}

#[test]
fn a_table_is_summed_and_a_new_file_written() {
    let Some(python) = python() else { return };
    let desk = Desk::new();
    desk.write("비용.csv", "tea,3\nbread,4\n차,5\n");
    let said = desk.prints(
        &python,
        r#"
import csv, tempfile
rows = list(csv.reader(open("비용.csv", encoding="utf-8")))
total = sum(int(cost) for _, cost in rows)
with tempfile.TemporaryFile("w") as scratch:
    scratch.write("a folder for what lies about")
open("합계.txt", "w").write(f"합계 {total}")
print("합계", total)
"#,
    );
    assert_eq!(
        (said.as_str(), &*desk.read("합계.txt")),
        ("합계 12\n", "합계 12")
    );
    assert_eq!(
        desk.names().len(),
        2,
        "and nothing else is left: {:?}",
        desk.names()
    );
}

#[test]
fn an_error_is_told_by_the_programs_own_lines() {
    let Some(python) = python() else { return };
    let desk = Desk::new();
    let ran = desk.runs(&python, "print('before')\ntotal = 0\nprint(1 / total)\n");
    assert_eq!(ran.end, End::Failed);
    assert!(
        ran.said.starts_with("before\nTraceback (most recent call last):\n  File \"program.py\", line 3, in <module>\n    print(1 / total)\n"),
        "{}",
        ran.said
    );
    assert!(
        ran.said.ends_with("ZeroDivisionError: division by zero\n"),
        "{}",
        ran.said
    );
    let ran = desk.runs(&python, "print('a'\nx = 1\n");
    assert!(
        ran.end == End::Failed && ran.said.contains("File \"program.py\", line "),
        "{}",
        ran.said
    );
    assert!(
        ran.said.contains("SyntaxError") && !ran.said.contains("start.py"),
        "{}",
        ran.said
    );
    for (source, end, said) in [
        ("import sys\nsys.exit()", End::Done, ""),
        (
            "import sys\nsys.exit(3)",
            End::Failed,
            "It ended itself with exit status 3.",
        ),
        (
            "raise SystemExit('no rows')",
            End::Failed,
            "no rows\nIt ended itself with exit status 1.",
        ),
        (
            "import os\nprint('x', end='')\nos._exit(4)",
            End::Failed,
            "x\nIt ended itself with exit status 4.",
        ),
        (
            "import os\nos.kill(os.getpid(), 9)",
            End::Failed,
            "The system ended it, by signal 9.",
        ),
    ] {
        let ran = desk.runs(&python, source);
        assert_eq!((ran.end, ran.said.as_str()), (end, said), "{source}");
    }
    // The interpreter itself breaks: that ends this one process, with a word on where it was.
    let ran = desk.runs(&python, "import ctypes\nctypes.string_at(0)\n");
    assert!(
        ran.end == End::Failed && ran.said.contains("program.py\", line 2"),
        "{}",
        ran.said
    );
}

#[test]
fn what_is_printed_comes_in_its_order_however_much_it_is() {
    let Some(python) = python() else { return };
    let desk = Desk::new();
    let said = desk.prints(
        &python,
        "import sys\nfor number in range(3):\n    print('out', number)\n    print('error', number, file=sys.stderr)\n",
    );
    assert_eq!(said, "out 0\nerror 0\nout 1\nerror 1\nout 2\nerror 2\n");
    let said = desk.prints(
        &python,
        "import sys\nfor number in range(300):\n    sys.stdout.write('%06d ' % number + 'x' * 99992 + '\\n')\n",
    );
    assert!(
        said.starts_with("[This printed 30000000 bytes, "),
        "{}",
        &said[..100]
    );
    assert!(
        said.contains("\n000000 xxx") && said[said.len() - 100_000..].starts_with("000299 xxx")
    );
}

#[test]
fn a_program_ends_at_the_end_of_its_time_and_when_the_run_is_stopped() {
    let Some(python) = python() else { return };
    let desk = Desk::new();
    // It says who it is, will not be told to end, closes what it prints to and goes on.
    let endless = r#"
import os, signal, time
for sign in (signal.SIGTERM, signal.SIGINT, signal.SIGHUP):
    signal.signal(sign, signal.SIG_IGN)
open("who", "w").write(str(os.getpid()))
print("still here", flush=True)
os.close(1), os.close(2)
while True:
    time.sleep(0.01)
"#;
    let started = Instant::now();
    let ran = desk.runs_for(&python, endless, Duration::from_secs(3));
    assert_eq!(
        (ran.end, ran.said.as_str()),
        (End::TimedOut, "still here\n")
    );
    assert!(
        started.elapsed() < Duration::from_secs(20),
        "{:?}",
        started.elapsed()
    );
    assert!(!is_there(&desk.read("who")));
    fs::remove_file(desk.path("who")).unwrap();

    let ran = thread::scope(|scope| {
        scope.spawn(|| {
            while !desk.path("who").exists() {
                thread::sleep(Duration::from_millis(5));
            }
            desk.stopped.store(true, Ordering::Release);
        });
        desk.runs_for(&python, endless, Duration::MAX)
    });
    assert_eq!(ran.end, End::Stopped);
    assert!(!is_there(&desk.read("who")));
    // A run that was stopped before it began starts none.
    fs::remove_file(desk.path("who")).unwrap();
    assert_eq!(desk.runs(&python, endless).end, End::Stopped);
    assert!(!desk.path("who").exists());
}

#[test]
fn two_run_in_one_folder_at_the_same_time() {
    let Some(python) = python() else { return };
    let desk = Desk::new();
    // Each waits until the other is there, so neither ends before both have run.
    let source = |own: &str, other: &str| {
        format!(
            "import os, tempfile, time\nopen('{own}', 'w').write(tempfile.gettempdir())\nwhile not os.path.exists('{other}') or not os.path.getsize('{other}'):\n    time.sleep(0.01)\nprint('{own} saw {other}')\n"
        )
    };
    thread::scope(|scope| {
        let one = scope.spawn(|| desk.prints(&python, &source("one", "two")));
        assert_eq!(desk.prints(&python, &source("two", "one")), "two saw one\n");
        assert_eq!(one.join().unwrap(), "one saw two\n");
    });
    assert_ne!(
        desk.read("one"),
        desk.read("two"),
        "each has a temporary folder of its own"
    );
    for own in [desk.read("one"), desk.read("two")] {
        assert!(!Path::new(&own).exists(), "which is gone with it");
    }
}

#[test]
fn what_it_leaves_can_be_read_and_removed_and_none_of_it_started() {
    let Some(python) = python() else { return };
    let desk = Desk::new();
    desk.prints(
        &python,
        r##"
import os, stat
os.mkdir("closed")
open("closed/kept.txt", "w").write("kept")
open("run.command", "w").write("#!/bin/sh\n")
os.chmod("run.command", 0o777)
os.chflags("closed/kept.txt", stat.UF_IMMUTABLE)
os.chmod("closed", 0)
"##,
    );
    assert_eq!(desk.read("closed/kept.txt"), "kept");
    let mode = fs::metadata(desk.path("run.command"))
        .unwrap()
        .permissions()
        .mode();
    assert_eq!(mode & 0o111, 0, "{mode:o}");
    fs::remove_dir_all(desk.path("closed")).unwrap();
}

#[test]
fn the_packages_it_is_told_to_have_work_there() {
    let Some(python) = python() else { return };
    let desk = Desk::new();
    let python = find::tried((*python).clone()).expect("they can be tried");
    eprintln!("{}", python.told());
    let imports: String = python
        .packages
        .iter()
        .map(|package| format!("import {}\n", package.module))
        .collect();
    assert_eq!(
        desk.prints(&python, &format!("{imports}print('all there')")),
        "all there\n"
    );
    if python
        .packages
        .iter()
        .any(|package| package.name == "matplotlib")
    {
        desk.prints(&python, "import matplotlib.pyplot as plt\nplt.plot([1, 3, 2])\nplt.title('차트')\nplt.savefig('chart.png')");
        assert!(
            fs::read(desk.path("chart.png"))
                .unwrap()
                .starts_with(b"\x89PNG")
        );
    }
}

/// What is kept for the next time, such as the list of the fonts, is there for every program, and its own folder goes with it
/// whatever it did to it.
#[test]
fn what_is_kept_is_handed_to_it_and_its_own_folder_goes_whatever_it_did() {
    let Some(python) = python() else { return };
    let python = Python {
        kept: vec![("fonts.json".into(), b"kept".to_vec())],
        ..(*python).clone()
    };
    let said = Desk::new().prints(
        &python,
        r#"
import os, stat
print(open(os.path.join(os.environ["MPLCONFIGDIR"], "fonts.json")).read())
home = os.environ["HOME"]
os.mkdir(home + "/closed")
open(home + "/closed/locked", "w").close()
os.chflags(home + "/closed/locked", stat.UF_IMMUTABLE)
os.chmod(home + "/closed", 0)
print(home, end="")
"#,
    );
    let (kept, home) = said.split_once('\n').unwrap();
    assert_eq!(kept, "kept");
    assert!(Path::new(home).is_absolute() && !Path::new(home).exists());
}

#[test]
fn a_program_without_a_folder_is_not_run() {
    let Some(python) = python() else { return };
    let desk = Desk::new();
    desk.write("a file", "");
    for name in ["not there", "a file"] {
        let program = Program {
            source: "",
            folder: &desk.path(name),
            wait: LONG,
            stopped: Arc::default(),
        };
        assert!(run(&python, &program).is_err(), "{name}");
    }
}
