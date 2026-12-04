use std::{
    io::Write,
    process::{Command, Stdio},
};

use super::SERVICE;

fn attributes(account: &str) -> [&str; 4] {
    ["service", SERVICE, "account", account]
}

/// The Secret Service gives no way to ask without reading.
pub(super) fn has(account: &str) -> bool {
    read(account).is_some()
}

pub(super) fn read(account: &str) -> Option<Vec<u8>> {
    let output = Command::new("secret-tool")
        .arg("lookup")
        .args(attributes(account))
        .output()
        .ok()?;
    // `secret-tool` ends the value with a newline only when it writes to a terminal.
    output.status.success().then_some(output.stdout)
}

pub(super) fn save(account: &str, value: &[u8]) -> bool {
    let Ok(mut child) = Command::new("secret-tool")
        .args(["store", "--label=Sid memory vault"])
        .args(attributes(account))
        .stdin(Stdio::piped())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .spawn()
    else {
        return false;
    };
    let written = child
        .stdin
        .take()
        .is_some_and(|mut input| input.write_all(value).is_ok());
    child.wait().is_ok_and(|status| status.success()) && written
}

pub(super) fn delete(account: &str) {
    let _ = Command::new("secret-tool")
        .arg("clear")
        .args(attributes(account))
        .status();
}
