//! Sid's setup program for Windows. Run as it is, it installs the Sid it carries for the signed-in user, without
//! administrator rights, and opens it. `--uninstall` (Settings > Apps runs it so) removes it and keeps the profiles.
//! `--quiet` shows no window and opens nothing.
//!
//! Sid goes to `%LOCALAPPDATA%\Programs\Sid`, a folder the person owns, so the app can update itself there.

#![cfg_attr(windows, windows_subsystem = "windows")]
#![cfg_attr(not(windows), allow(dead_code))]

mod files;
mod payload;
#[cfg(windows)]
mod system;
#[cfg(windows)]
mod ui;

#[cfg(windows)]
fn main() -> std::process::ExitCode {
    let said = |flag: &str| std::env::args().skip(1).any(|argument| argument == flag);
    let quiet = said("--quiet");
    ui::prepare();
    let done = if said("--uninstall") {
        remove(quiet)
    } else {
        set_up(quiet)
    };
    match done {
        Ok(()) => std::process::ExitCode::SUCCESS,
        Err(message) => {
            if !quiet {
                ui::error(&message);
            }
            std::process::ExitCode::FAILURE
        }
    }
}

#[cfg(windows)]
fn set_up(quiet: bool) -> Result<(), String> {
    let program =
        std::env::current_exe().map_err(|error| format!("Setup cannot find itself: {error}"))?;
    let places = system::places()?;
    let version = loop {
        let installed = if quiet {
            files::install(&program, &places)
        } else {
            ui::while_working("Installing Sid…", || files::install(&program, &places))?
        };
        match installed {
            Ok(version) => break version,
            Err(files::Failure::Running) if !quiet && ui::retry(RUNNING) => {}
            Err(files::Failure::Running) => return Err(RUNNING.into()),
            Err(files::Failure::Other(message)) => return Err(message),
        }
    };
    system::register(&places, &version)?;
    if !quiet {
        system::launch(&places)?;
    }
    Ok(())
}

#[cfg(windows)]
fn remove(quiet: bool) -> Result<(), String> {
    let places = system::places()?;
    if !quiet
        && !ui::confirm(
            "Remove Sid from this computer?\n\nYour profiles, history and passwords are kept.",
        )
    {
        return Ok(());
    }
    loop {
        match files::remove(&places) {
            Ok(()) => break,
            Err(files::Failure::Running) if !quiet && ui::retry(RUNNING) => {}
            Err(files::Failure::Running) => return Err(RUNNING.into()),
            Err(files::Failure::Other(message)) => return Err(message),
        }
    }
    system::unregister(&places)?;
    if !quiet {
        ui::info("Sid was removed.");
    }
    // Last: the program running now is in that folder.
    system::remove_setup_later(&places)
}

#[cfg(windows)]
const RUNNING: &str = "Sid is running. Quit Sid, then try again.";

#[cfg(not(windows))]
fn main() {
    eprintln!("sid-setup installs Sid on Windows only.");
}
