use std::{fs, path::Path};

use super::{Report, build, copy_end, kept_log, secrets};

fn write(path: &Path, text: &str) {
    fs::create_dir_all(path.parent().unwrap()).unwrap();
    fs::write(path, text).unwrap();
}

#[test]
fn what_a_task_names_as_secret_is_found() {
    let task =
        "Hi, can you create apple account with current email?\n\nUse password of `Test.1234!`";
    assert_eq!(secrets(task), vec!["Test.1234!".to_owned()]);
    assert_eq!(
        secrets("비밀번호는 hunter2024 입니다"),
        vec!["hunter2024".to_owned()]
    );
    assert_eq!(
        secrets("password: s3cr3t-pass"),
        vec!["s3cr3t-pass".to_owned()]
    );
    assert!(secrets("ping the server and check the pink page").is_empty());
    assert!(secrets("book a table for two").is_empty());
}

#[test]
fn only_sids_kept_logs_go_in() {
    for name in [
        "diagnostics.log",
        "diagnostics.1.log",
        "debug.log",
        "debug.3.log",
    ] {
        assert!(kept_log(name), "{name}");
    }
    for name in [
        "diagnostics.x.log",
        "debug.log.bak",
        "Local State",
        "debug..log",
        "diagnostics.1.txt",
    ] {
        assert!(!kept_log(name), "{name}");
    }
}

#[test]
fn a_long_log_keeps_its_end() {
    let folder = tempfile::tempdir().unwrap();
    let from = folder.path().join("debug.log");
    fs::write(&from, "first half, second half").unwrap();
    let to = folder.path().join("copy.log");
    copy_end(&from, &to, 11).unwrap();
    let copied = fs::read_to_string(&to).unwrap();
    assert_eq!(
        copied,
        "(the first 12 bytes of this log are left out)\nsecond half"
    );
}

#[test]
fn a_report_holds_the_logs_and_runs_but_no_task_or_page() {
    let data = tempfile::tempdir().unwrap();
    let root = data.path();
    write(
        &root.join("chromium/diagnostics.log"),
        "window: 0x2d6e is in no Space",
    );
    write(&root.join("chromium/debug.1.log"), "the launch before");
    write(&root.join("chromium/Local State"), "{}");
    write(&root.join("chromium/pending/one.dmp"), "MDMP");
    write(&root.join("panic.log"), "quit asked");
    let run = root.join("runs/20261220-220727-8cd6");
    write(&run.join("task.md"), "Use password of `Test.1234!`");
    write(&run.join("ending.json"), r#"{"cause":"running"}"#);
    let page = run.join("d3056b3b");
    write(
        &page.join("timeline.txt"),
        "step 1 typed Test.1234! into the box",
    );
    write(&page.join("session.json"), "Test.1234!");
    write(&page.join("001.model.json"), "the model's input");
    write(&page.join("001.page.txt"), "what the page showed");
    write(&page.join("001.jpg"), "a screenshot");
    let downloads = tempfile::tempdir().unwrap();
    let report = Report {
        root,
        into: downloads.path(),
        label: "2026-12-20 22.40.12",
        version: "2.4.0",
        windows: &["window 0x2d6e (GPUIWindow) level 0".to_owned()],
        system: &["Sid 2.4.0".to_owned()],
    };
    let folder = build(&report).unwrap();
    assert_eq!(
        folder.file_name().unwrap(),
        "Sid Report 2026-12-20 22.40.12"
    );
    let read = |path: &str| fs::read_to_string(folder.join(path)).ok();
    assert!(
        read("README.txt")
            .unwrap()
            .contains("Nothing was sent anywhere")
    );
    assert_eq!(
        read("windows.txt").unwrap(),
        "window 0x2d6e (GPUIWindow) level 0\n"
    );
    assert_eq!(read("system.txt").unwrap(), "Sid 2.4.0\n");
    assert_eq!(
        read("logs/diagnostics.log").unwrap(),
        "window: 0x2d6e is in no Space"
    );
    assert_eq!(read("logs/debug.1.log").unwrap(), "the launch before");
    assert_eq!(read("logs/panic.log").unwrap(), "quit asked");
    assert!(read("logs/Local State").is_none());
    assert_eq!(read("crashes/one.dmp").unwrap(), "MDMP");
    let run_in = "agent-runs/20261220-220727-8cd6";
    assert_eq!(
        read(&format!("{run_in}/ending.json")).unwrap(),
        r#"{"cause":"running"}"#
    );
    assert_eq!(
        read(&format!("{run_in}/d3056b3b/timeline.txt")).unwrap(),
        "step 1 typed [removed] into the box"
    );
    for left_out in [
        "task.md",
        "d3056b3b/session.json",
        "d3056b3b/001.model.json",
        "d3056b3b/001.page.txt",
        "d3056b3b/001.jpg",
    ] {
        assert!(!folder.join(run_in).join(left_out).exists(), "{left_out}");
    }
    // A second report in the same second gets a name of its own.
    let second = build(&report).unwrap();
    assert_eq!(
        second.file_name().unwrap(),
        "Sid Report 2026-12-20 22.40.12 (2)"
    );
}
