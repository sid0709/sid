//! Sid's setup program for Windows. Run as it is, it installs the Sid it carries for the signed-in user, without
//! administrator rights, and offers to open it. `--uninstall` (Settings > Apps runs it so) removes it and keeps the
//! profiles unless the person asks otherwise. `--quiet` shows no window, opens nothing and keeps everything.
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

/// Why setup stopped short of its end.
#[cfg(windows)]
enum Stopped {
    /// The person said no.
    Cancelled,
    Failed(String),
}

#[cfg(windows)]
impl From<String> for Stopped {
    fn from(message: String) -> Self {
        Self::Failed(message)
    }
}

#[cfg(windows)]
fn main() -> std::process::ExitCode {
    let said = |flag: &str| std::env::args().skip(1).any(|argument| argument == flag);
    let quiet = said("--quiet");
    ui::prepare();
    // A developer's build shows every page in turn and changes nothing, to look at the design.
    #[cfg(debug_assertions)]
    if said("--preview") {
        preview();
        return std::process::ExitCode::SUCCESS;
    }
    let done = if said("--uninstall") {
        remove(quiet)
    } else {
        set_up(quiet)
    };
    match done {
        Ok(()) => std::process::ExitCode::SUCCESS,
        Err(stopped) => {
            if let Stopped::Failed(message) = stopped
                && !quiet
            {
                ui::error(&message);
            }
            std::process::ExitCode::FAILURE
        }
    }
}

/// What a running Sid is told to do; its tray icon stays when its windows are closed.
#[cfg(windows)]
const QUIT_TO_INSTALL: &str = "Quit Sid to finish installing: right-click its icon by the clock and choose Quit Sid.";
#[cfg(windows)]
const QUIT_TO_REMOVE: &str = "Quit Sid to remove it: right-click its icon by the clock and choose Quit Sid.";

#[cfg(windows)]
fn set_up(quiet: bool) -> Result<(), Stopped> {
    let program =
        std::env::current_exe().map_err(|error| format!("Setup cannot find itself: {error}"))?;
    let places = system::places()?;
    if quiet {
        let version = files::install(&program, &places, &|_, _| {}).map_err(failure)?;
        system::register(&places, &version)?;
        return Ok(());
    }
    let upgrading = places.app().join("SID.exe").is_file();
    let mut setup = ui::Setup::open()?;
    let version = loop {
        let installed = setup.while_working(
            "Installing Sid",
            "For your account only. No administrator needed.",
            |report| files::install(&program, &places, report),
        )?;
        match installed {
            Ok(version) => break version,
            Err(files::Failure::Running) if setup.running(QUIT_TO_INSTALL) => {}
            Err(files::Failure::Running) => return Err(Stopped::Cancelled),
            Err(files::Failure::Other(message)) => return Err(message.into()),
        }
    };
    system::register(&places, &version)?;
    // A new install offers the shortcut; an upgrade keeps what the person had.
    let ready = setup.ready(!upgrading || system::has_desktop_shortcut());
    drop(setup);
    system::set_desktop_shortcut(&places, ready.shortcut)?;
    if ready.open {
        system::launch(&places)?;
    }
    if ready.default_browser {
        system::choose_default_browser()?;
    }
    Ok(())
}

#[cfg(windows)]
fn remove(quiet: bool) -> Result<(), Stopped> {
    let places = system::places()?;
    if quiet {
        files::remove(&places).map_err(failure)?;
        system::unregister(&places)?;
        // Last: the program running now is in that folder.
        return Ok(system::remove_setup_later(&places)?);
    }
    let mut setup = ui::Setup::open()?;
    let Some(delete_data) = setup.remove() else {
        return Err(Stopped::Cancelled);
    };
    loop {
        let removed =
            setup.while_working("Removing Sid", "", |_| files::remove(&places))?;
        match removed {
            Ok(()) => break,
            Err(files::Failure::Running) if setup.running(QUIT_TO_REMOVE) => {}
            Err(files::Failure::Running) => return Err(Stopped::Cancelled),
            Err(files::Failure::Other(message)) => return Err(message.into()),
        }
    }
    if delete_data {
        let data = system::data_folder()?;
        setup
            .while_working("Removing Sid", "Deleting your Sid data.", |_| {
                files::delete_data(&data)
            })?
            .map_err(failure)?;
    }
    system::unregister(&places)?;
    setup.removed();
    drop(setup);
    // Last: the program running now is in that folder.
    Ok(system::remove_setup_later(&places)?)
}

#[cfg(all(windows, debug_assertions))]
fn preview() {
    let Ok(mut setup) = ui::Setup::open() else {
        return;
    };
    let _ = setup.while_working(
        "Installing Sid",
        "For your account only. No administrator needed.",
        |report| {
            for percent in 0..=100 {
                report(percent, "Copying the browser");
                std::thread::sleep(std::time::Duration::from_millis(30));
            }
        },
    );
    setup.running(QUIT_TO_INSTALL);
    setup.ready(true);
    setup.remove();
    setup.removed();
}

#[cfg(windows)]
fn failure(failure: files::Failure) -> Stopped {
    match failure {
        files::Failure::Running => Stopped::Failed("Sid is running. Quit Sid, then try again.".into()),
        files::Failure::Other(message) => Stopped::Failed(message),
    }
}

#[cfg(not(windows))]
fn main() {
    eprintln!("sid-setup installs Sid on Windows only.");
}
