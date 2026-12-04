use std::{env, io, os::windows::process::CommandExt as _, process::Command};

const PROG_ID: &str = "SidHTML";
const CLIENT: &str = r"HKCU\Software\Clients\StartMenuInternet\Sid";

fn registry() -> Command {
    let mut command = Command::new("reg.exe");
    command.creation_flags(0x0800_0000);
    command
}

pub(crate) fn is_default() -> Option<bool> {
    for scheme in ["http", "https"] {
        let key = format!(
            r"HKCU\Software\Microsoft\Windows\Shell\Associations\UrlAssociations\{scheme}\UserChoice"
        );
        let result = registry()
            .args(["query", &key, "/v", "ProgId"])
            .output()
            .ok()?;
        if !result.status.success()
            || !String::from_utf8_lossy(&result.stdout)
                .split_whitespace()
                .any(|word| word.eq_ignore_ascii_case(PROG_ID))
        {
            return Some(false);
        }
    }
    Some(true)
}

pub(crate) fn register() -> io::Result<()> {
    let path = env::current_exe()?;
    let path = path
        .to_str()
        .ok_or_else(|| io::Error::other("Sid’s installation path cannot be registered."))?;
    let open = format!("\"{path}\" \"%1\"");
    let class = format!(r"HKCU\Software\Classes\{PROG_ID}");
    let capabilities = format!(r"{CLIENT}\Capabilities");
    let icon = format!("\"{path}\",0");
    let values = [
        (CLIENT.into(), "", "Sid"),
        (
            format!(r"{CLIENT}\shell\open\command"),
            "",
            &format!("\"{path}\""),
        ),
        (class.clone(), "", "Sid HTML Document"),
        (format!(r"{class}\shell\open\command"), "", &open),
        (format!(r"{class}\DefaultIcon"), "", &icon),
        (capabilities.clone(), "ApplicationName", "Sid"),
        (
            capabilities.clone(),
            "ApplicationDescription",
            "Sid browser",
        ),
        (format!(r"{capabilities}\URLAssociations"), "http", PROG_ID),
        (format!(r"{capabilities}\URLAssociations"), "https", PROG_ID),
        (
            format!(r"{capabilities}\FileAssociations"),
            ".html",
            PROG_ID,
        ),
        (format!(r"{capabilities}\FileAssociations"), ".htm", PROG_ID),
        (
            r"HKCU\Software\RegisteredApplications".into(),
            "Sid",
            r"Software\Clients\StartMenuInternet\Sid\Capabilities",
        ),
    ];
    for (key, name, value) in values {
        let mut command = registry();
        command.args(["add", &key]);
        if name.is_empty() {
            command.arg("/ve");
        } else {
            command.args(["/v", name]);
        }
        if !command
            .args(["/t", "REG_SZ", "/d", value, "/f"])
            .output()?
            .status
            .success()
        {
            return Err(io::Error::other(
                "Windows could not register Sid as a browser.",
            ));
        }
    }
    Ok(())
}
