use std::{
    io::Write,
    process::{Command, Stdio},
};

use super::SERVICE;

pub(super) fn read(account: &str) -> Result<Option<Vec<u8>>, String> {
    let output = Command::new("secret-tool")
        .args(["lookup", "service", SERVICE, "account", account])
        .output()
        .map_err(
            |_| "Install secret-tool and unlock your desktop’s Secret Service to use this feature.",
        )?;
    if output.status.success() {
        let mut key = output.stdout;
        while matches!(key.last(), Some(b'\r' | b'\n')) {
            key.pop();
        }
        return Ok(Some(key));
    }
    if output.status.code() == Some(1) && output.stderr.is_empty() {
        return Ok(None);
    }
    Err("The desktop’s Secret Service could not unlock this profile.".into())
}

pub(super) fn save(account: &str, key: &[u8]) -> Result<(), String> {
    let mut child = Command::new("secret-tool")
        .args([
            "store",
            "--label=Sid profile encryption key",
            "service",
            SERVICE,
            "account",
            account,
        ])
        .stdin(Stdio::piped())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .spawn()
        .map_err(|_| "Could not open the desktop’s Secret Service.")?;
    let write = child
        .stdin
        .take()
        .ok_or("Secret Service did not accept input.")?
        .write_all(key);
    if child.wait().is_ok_and(|status| status.success()) && write.is_ok() {
        return Ok(());
    }
    Err("The desktop’s Secret Service could not store this key.".into())
}
