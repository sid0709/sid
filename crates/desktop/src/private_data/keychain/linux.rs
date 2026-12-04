use std::{
    io::Write,
    process::{Command, Stdio},
};

pub(super) fn read(service: &str, account: &str) -> Result<Option<Vec<u8>>, String> {
    let output = Command::new("secret-tool")
        .args(["lookup", "service", service, "account", account])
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

pub(super) fn save(service: &str, account: &str, label: &str, key: &[u8]) -> Result<(), String> {
    let label = format!("--label={label}");
    let mut child = Command::new("secret-tool")
        .args(["store", &label, "service", service, "account", account])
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

pub(super) fn delete(service: &str, account: &str) -> Result<(), String> {
    // `clear` succeeds whether or not there was such a secret.
    Command::new("secret-tool")
        .args(["clear", "service", service, "account", account])
        .status()
        .ok()
        .filter(std::process::ExitStatus::success)
        .map(|_| ())
        .ok_or_else(|| "The desktop’s Secret Service could not forget a password.".into())
}
