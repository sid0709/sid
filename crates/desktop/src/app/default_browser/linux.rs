use std::{env, fs, io, process::Command};

const ENTRY: &str = "sid-browser.desktop";

pub(crate) fn is_default() -> Option<bool> {
    let result = Command::new("xdg-settings")
        .args(["get", "default-web-browser"])
        .output()
        .ok()?;
    result
        .status
        .success()
        .then(|| String::from_utf8_lossy(&result.stdout).trim() == ENTRY)
}

pub(crate) fn register() -> io::Result<()> {
    let path = env::current_exe()?;
    let program = path
        .to_str()
        .filter(|path| !path.contains(['\r', '\n']))
        .ok_or_else(|| io::Error::other("Sid’s installation path cannot be registered."))?;
    let program = program
        .replace('\\', "\\\\\\\\")
        .replace('"', "\\\\\"")
        .replace('`', "\\\\`")
        .replace('$', "\\\\$")
        .replace('%', "%%");
    let directory = dirs::data_dir()
        .ok_or_else(|| io::Error::other("No application directory."))?
        .join("applications");
    fs::create_dir_all(&directory)?;
    fs::write(
        directory.join(ENTRY),
        format!(
            "[Desktop Entry]\nType=Application\nName=Sid\nExec=\"{program}\" %u\nTerminal=false\nCategories=Network;WebBrowser;\nMimeType=text/html;x-scheme-handler/http;x-scheme-handler/https;\n"
        ),
    )?;
    if Command::new("xdg-settings")
        .args(["set", "default-web-browser", ENTRY])
        .status()?
        .success()
    {
        Ok(())
    } else {
        Err(io::Error::other(
            "Your desktop rejected the default browser change.",
        ))
    }
}
