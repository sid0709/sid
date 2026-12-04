use std::{
    io,
    path::{Path, PathBuf},
};

pub(crate) fn early_action() -> Option<u8> {
    let mut args = std::env::args_os().skip(1);
    let first = args.next()?;
    if args.next().is_some() {
        return None;
    }
    match first.to_str()? {
        "--help" | "-h" => {
            println!(
                "Sid {}\n\nUsage: sid [URL ...]\n       sid --version\n       sid --help\n\nOpen Settings: sid sid://settings",
                env!("CARGO_PKG_VERSION")
            );
            Some(0)
        }
        "--version" | "-V" => {
            println!("Sid {}", env!("CARGO_PKG_VERSION"));
            Some(0)
        }
        _ => None,
    }
}

pub(crate) fn install(folder: &Path) -> io::Result<PathBuf> {
    let target = std::env::current_exe()?.canonicalize()?;
    #[cfg(unix)]
    {
        let command = folder.join("sid");
        if std::fs::read_link(&command).is_ok_and(|path| path == target) {
            return Ok(command);
        }
        std::os::unix::fs::symlink(&target, &command)?;
        Ok(command)
    }
    #[cfg(target_os = "windows")]
    {
        use std::io::Write as _;
        let executable = target
            .to_str()
            .ok_or_else(|| io::Error::other("Use a Unicode path for Sid."))?;
        if executable.contains(['\r', '\n', '"']) {
            return Err(io::Error::other(
                "Sid’s path cannot be written to a command file.",
            ));
        }
        let command = folder.join("sid.cmd");
        let mut file = std::fs::OpenOptions::new()
            .write(true)
            .create_new(true)
            .open(&command)?;
        let executable = executable.replace('%', "%%");
        if let Err(error) = write!(
            file,
            "@echo off\r\nsetlocal DisableDelayedExpansion\r\n\"{executable}\" %*\r\n"
        ) {
            drop(file);
            let _ = std::fs::remove_file(&command);
            return Err(error);
        }
        Ok(command)
    }
}
