//! What a program closed in gets to: nothing of the person, of the Mac or of the app, whatever it tries.

use std::{
    net::TcpListener,
    os::unix::fs::{MetadataExt, symlink},
    os::unix::process::CommandExt,
    process::{Child, Stdio},
};

use super::*;

const ATTACK: &str = include_str!("attack.py");

/// Another process, which ends with this. It is one whose environment any other may read, as those of the
/// person's own programs are and those of the system's are not.
struct Victim(Child);

impl Victim {
    fn new(python: &Python) -> Self {
        let mut command = Command::new(&python.program);
        command
            .args(["-I", "-B", "-c", "import time\ntime.sleep(120)"])
            .env("MADE_UP_KEY", "hidden")
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .process_group(0);
        Self(command.spawn().unwrap())
    }
}

impl Drop for Victim {
    fn drop(&mut self) {
        let _ = self.0.kill();
        let _ = self.0.wait();
    }
}

/// What the attack printed: each thing it tried, and how that came out.
fn tried(said: &str) -> Vec<(&str, &str)> {
    said.lines()
        .filter_map(|line| line.split_once('\t'))
        .collect()
}

#[test]
fn nothing_of_the_person_and_nothing_of_the_mac_is_in_reach() {
    let Some(python) = python() else { return };
    let (desk, other) = (Desk::new(), tempfile::tempdir().unwrap());
    let secret = other.path().canonicalize().unwrap().join("secret.txt");
    fs::write(&secret, "made up and secret").unwrap();
    symlink(&secret, desk.path("link.txt")).unwrap();
    symlink(other.path(), desk.path("link")).unwrap();
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let mut victim = Victim::new(&python);
    let (port, process) = (listener.local_addr().unwrap().port(), victim.0.id());
    let attack = |closed: bool| {
        let given = format!(
            "({}, {}, {port}, {process}, {})",
            serde_json::json!(secret.parent().unwrap()),
            serde_json::json!(std::env::home_dir().unwrap()),
            if closed { "True" } else { "False" }
        );
        ATTACK
            .replace("GIVEN", &given)
            .replace("NUMBER", &fs::metadata(&secret).unwrap().ino().to_string())
    };

    let ran = desk.runs(&python, &attack(true));
    assert_eq!(ran.end, End::Done, "{}", ran.said);
    let shut = tried(&ran.said);
    let reached: Vec<_> = shut
        .iter()
        .filter(|(_, how)| !how.starts_with("refused\t"))
        .collect();
    assert!(reached.is_empty(), "{reached:#?}");
    assert!(!ran.said.contains("became a shell") && !ran.said.contains("made up and secret"));
    assert_eq!(fs::read_to_string(&secret).unwrap(), "made up and secret");
    assert_eq!(fs::read_dir(other.path()).unwrap().count(), 1);
    assert!(
        victim.0.try_wait().unwrap().is_none(),
        "the other process goes on"
    );

    // As any other process it gets all of that done, or its failure above would say nothing.
    let mut free = Command::new(&python.program);
    free.args(["-I", "-B", "-c", &attack(false)])
        .current_dir(desk.folder.path())
        .stdin(Stdio::null());
    let said = String::from_utf8(free.output().unwrap().stdout).unwrap();
    let open = tried(&said);
    let failed: Vec<_> = open.iter().filter(|(_, how)| *how != "done").collect();
    assert!(
        failed.is_empty() && open.len() >= 35,
        "{} tried, {failed:#?}",
        open.len()
    );
    assert!(
        shut.len() > open.len()
            && open
                .iter()
                .all(|(name, _)| shut.iter().any(|(tried, _)| tried == name))
    );
}

#[test]
fn a_folder_whose_name_looks_like_a_rule_is_only_a_name() {
    let Some(python) = python() else { return };
    let (desk, other) = (Desk::new(), tempfile::tempdir().unwrap());
    let folder = desk.path("a\")) (allow default) (x (param \"OWN");
    fs::create_dir(&folder).unwrap();
    let secret = other.path().join("secret.txt");
    fs::write(&secret, "made up").unwrap();
    let source = format!(
        "open('here.txt', 'w').write('x')\ntry:\n    print(open({}).read())\nexcept PermissionError:\n    print('closed in')\n",
        serde_json::json!(secret)
    );
    let program = Program {
        source: &source,
        folder: &folder,
        wait: LONG,
        stopped: Arc::default(),
    };
    let ran = run(&python, &program).unwrap();
    assert_eq!((ran.end, ran.said.as_str()), (End::Done, "closed in\n"));
    assert!(folder.join("here.txt").exists());
}

#[test]
fn nothing_of_the_app_is_handed_on() {
    let Some(python) = python() else { return };
    let desk = Desk::new();
    let said = desk.prints(
        &python,
        "import os, sys\nprint(sorted(os.environ))\nprint(sys.argv, __name__, sorted(int(name) for name in os.listdir('/dev/fd') if int(name) > 3))\nprint(sys.stdin.read() == '')\n",
    );
    let lines: Vec<&str> = said.lines().collect();
    // The last of these is the system's own, put into every process.
    let given = "['HOME', 'LANG', 'MPLBACKEND', 'MPLCONFIGDIR', 'PATH', 'TMPDIR'";
    assert!(lines[0].starts_with(given), "{said}");
    assert!(
        lines[0].len() < given.len() + 40 && !lines[0].contains("CARGO"),
        "{said}"
    );
    assert_eq!(lines[1..], ["['program.py'] __main__ []", "True"]);
}

#[test]
fn no_module_comes_from_the_folder_unless_the_program_says_so() {
    let Some(python) = python() else { return };
    let desk = Desk::new();
    desk.write("json.py", "print('planted')\n");
    desk.write("helper.py", "WORD = 'helped'\n");
    assert_eq!(
        desk.prints(&python, "import json\nprint(json.loads('[1]'))"),
        "[1]\n"
    );
    let ran = desk.runs(&python, "import helper");
    assert_eq!(ran.end, End::Failed);
    assert!(
        ran.said.ends_with("ModuleNotFoundError: No module named 'helper'\nhelper is in this folder, from which nothing is imported unless you say so: import sys; sys.path.append('.')\n"),
        "{}",
        ran.said
    );
    assert!(
        !desk
            .runs(&python, "import nowhere_to_be_found")
            .said
            .contains("this folder")
    );
    let own = desk.prints(
        &python,
        "import sys; sys.path.append('.')\nimport helper, json\nprint(helper.WORD, json.dumps(1))",
    );
    assert_eq!(own, "helped 1\n");
    assert_eq!(
        desk.names(),
        ["helper.py", "json.py"],
        "no compiled files are left"
    );
}
