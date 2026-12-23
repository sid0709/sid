//! The Windows swap run for real: the PowerShell process `swap_on_exit` starts, on folders made
//! for the test. No run starts Sid, or anything else, afterwards.

use std::{
    fs,
    path::{Path, PathBuf},
    process::{Command, Stdio},
};

use super::{
    Swap,
    install::{detach, windows_helper},
};

/// A folder standing for a copy of Sid, holding a file that says which one it is.
fn copy(folder: &Path, name: &str, which: &str) -> PathBuf {
    let path = folder.join(name);
    fs::create_dir_all(&path).unwrap();
    fs::write(path.join("which"), which).unwrap();
    path
}

fn which(path: &Path) -> Option<String> {
    fs::read_to_string(path.join("which")).ok()
}

/// Runs the helper for a process that has already ended, so that it does not wait, and returns
/// its log.
fn run(updates: &Path, installed: &Path, incoming: &Path, swap: Swap) -> String {
    fs::create_dir_all(updates).unwrap();
    let mut gone = Command::new("cmd").args(["/c", "exit 0"]).spawn().unwrap();
    let pid = gone.id().to_string();
    gone.wait().unwrap();
    let log = updates.join("update.log");
    let executable = Path::new("SID.exe");
    let mut command =
        windows_helper(updates, &pid, installed, incoming, executable, &log, swap).unwrap();
    assert_eq!(
        command.get_current_dir(),
        Some(updates),
        "the helper must not work in the folder it moves"
    );
    if swap != Swap::Quiet {
        command.arg("-NoStart");
    }
    command
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null());
    detach(&mut command);
    assert!(command.status().unwrap().success());
    String::from_utf8_lossy(&fs::read(log).expect("the script ran and wrote its log")).into_owned()
}

#[test]
fn an_update_goes_in_and_the_copy_it_replaced_is_kept() {
    let folder = tempfile::tempdir().unwrap();
    let installed = copy(folder.path(), "My Apps/Sid", "1.0.0");
    let staged = copy(folder.path(), "updates/2.0.0/app", "2.0.0");
    let log = run(
        &folder.path().join("updates"),
        &installed,
        &staged,
        Swap::Quiet,
    );
    assert!(log.contains("kept the earlier one"), "{log}");
    assert_eq!(which(&installed).as_deref(), Some("2.0.0"));
    let kept = folder.path().join("My Apps/Sid.previous");
    assert_eq!(which(&kept).as_deref(), Some("1.0.0"));
    assert!(!staged.exists());
}

#[test]
fn going_back_puts_the_kept_copy_in_place() {
    let folder = tempfile::tempdir().unwrap();
    let installed = copy(folder.path(), "Sid", "2.0.0");
    let kept = copy(folder.path(), "Sid.previous", "1.0.0");
    let log = run(
        &folder.path().join("updates"),
        &installed,
        &kept,
        Swap::GoBack,
    );
    assert!(log.contains("Went back"), "{log}");
    assert_eq!(which(&installed).as_deref(), Some("1.0.0"));
    assert!(!kept.exists());
}

#[test]
fn a_swap_that_cannot_finish_leaves_the_installed_copy() {
    let folder = tempfile::tempdir().unwrap();
    let installed = copy(folder.path(), "Sid", "1.0.0");
    let missing = folder.path().join("updates/2.0.0/app");
    let log = run(
        &folder.path().join("updates"),
        &installed,
        &missing,
        Swap::Quiet,
    );
    assert!(log.contains("The swap failed"), "{log}");
    assert_eq!(which(&installed).as_deref(), Some("1.0.0"));
}
