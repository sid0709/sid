use std::{
    io,
    path::{Path, PathBuf},
};

use browser_core::{Tabs, resolve_address};
use gpui::App;

use super::{
    Profiles, WindowProfile, directory, new_browser_window, open_browser, open_window_with_tabs,
};

/// Opens a new window in the last-used profile.
pub(crate) const NEW_WINDOW: &str = "--new-window";
/// Opens a private window in the last-used profile.
pub(crate) const NEW_PRIVATE_WINDOW: &str = "--new-private-window";

/// What a launch asks Sid to open. Startup and a launch handed to the running Sid read
/// their arguments the same way.
#[derive(Default)]
pub(super) struct Launch {
    window: Option<NewWindow>,
    addresses: Vec<String>,
    /// Files of this computer's that the system handed over, as "Open with" does. A Mac hands
    /// them over another way than as arguments.
    #[cfg(not(target_os = "macos"))]
    files: Vec<PathBuf>,
    /// A site to open as an app (`--app=<address>`), and the profile it belongs to
    /// (`--app-profile=<id>`, the last used one without it). What a launcher of an app says.
    app: Option<String>,
    app_profile: Option<u64>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum NewWindow {
    Regular,
    Private,
}

impl Launch {
    /// Reads the arguments after the program's name; flags Sid does not know are ignored.
    pub(super) fn parse(args: impl IntoIterator<Item = String>) -> Self {
        let mut launch = Self::default();
        for arg in args {
            match arg.as_str() {
                NEW_PRIVATE_WINDOW => launch.window = Some(NewWindow::Private),
                NEW_WINDOW => {
                    launch.window.get_or_insert(NewWindow::Regular);
                }
                flag if flag.starts_with("--app=") => {
                    launch.app = browser_core::web_apps::app_address(&flag["--app=".len()..]);
                }
                flag if flag.starts_with("--app-profile=") => {
                    launch.app_profile = flag["--app-profile=".len()..].parse().ok();
                }
                flag if flag.starts_with('-') => {}
                // A path is not an address: resolved as one, it would be searched for on the web.
                #[cfg(not(target_os = "macos"))]
                argument if local_file(argument).is_some() => {
                    launch.files.extend(local_file(argument));
                }
                address => launch.addresses.push(resolve_address(address)),
            }
        }
        launch
    }

    /// Whether the launch names nothing to open, so startup may offer the profile picker.
    pub(super) fn is_empty(&self) -> bool {
        #[cfg(not(target_os = "macos"))]
        if !self.files.is_empty() {
            return false;
        }
        self.window.is_none() && self.addresses.is_empty() && self.app.is_none()
    }

    /// Opens the launch in the last-used profile. While that profile has no window, a
    /// regular launch restores its session as startup does.
    pub(super) fn open(self, cx: &mut App) -> io::Result<()> {
        #[cfg(not(target_os = "macos"))]
        if !self.files.is_empty() {
            return open_with_files(self, cx);
        }
        if self.is_empty() && super::onboarding::show_if_needed(cx) {
            return Ok(());
        }
        // An app's window, and nothing else unless something else was asked for as well.
        if let Some(address) = &self.app {
            let profile = self.app_profile.unwrap_or_else(|| directory(cx).last_used);
            let opened = super::web_apps::launch(profile, address, cx);
            if self.window.is_none() && self.addresses.is_empty() {
                return opened;
            }
            if let Err(error) = opened {
                eprintln!("Sid: could not open the app: {error}");
            }
        }
        let directory = directory(cx);
        let id = if directory.get(directory.last_used).is_some() {
            directory.last_used
        } else {
            0
        };
        let open = has_window(id, cx);
        match self.window {
            Some(NewWindow::Private) => open_new(WindowProfile::Incognito(id), self.addresses, cx),
            Some(NewWindow::Regular) if open => {
                open_new(WindowProfile::Regular(id), self.addresses, cx)
            }
            None if open && self.addresses.is_empty() => {
                new_browser_window(WindowProfile::Regular(id), cx)
            }
            _ => open_browser(Some(id), self.addresses, cx),
        }
    }
}

/// Opens the files of `launch` in the profile's newest window, once what else it names is open.
#[cfg(not(target_os = "macos"))]
fn open_with_files(mut launch: Launch, cx: &mut App) -> io::Result<()> {
    let files = std::mem::take(&mut launch.files);
    // Files alone open in the window there is.
    if launch.window.is_some() || !launch.addresses.is_empty() || launch.app.is_some() {
        launch.open(cx)?;
    }
    let directory = directory(cx);
    let id = if directory.get(directory.last_used).is_some() {
        directory.last_used
    } else {
        0
    };
    if !has_window(id, cx) {
        open_browser(Some(id), Vec::new(), cx)?;
    }
    open_files(id, files, cx);
    Ok(())
}

/// The argument as a file of this computer's: a whole path to one.
#[cfg(not(target_os = "macos"))]
fn local_file(argument: &str) -> Option<PathBuf> {
    let path = Path::new(argument);
    (path.is_absolute() && path.is_file()).then(|| path.to_path_buf())
}

/// Opens `files` in the newest window of the profile `id`, as files dropped on it open.
#[cfg(not(target_os = "macos"))]
fn open_files(id: u64, files: Vec<PathBuf>, cx: &mut App) {
    if files.is_empty() {
        return;
    }
    let open = cx.windows();
    let window = cx
        .global::<Profiles>()
        .windows
        .get(&id)
        .and_then(|windows| {
            windows
                .iter()
                .rev()
                .find(|window| open.contains(&(**window).into()))
                .copied()
        });
    if let Some(window) = window {
        let _ = window.update(cx, |browser, window, cx| {
            window.activate_window();
            browser.open_dropped_files(&files, window, cx);
        });
    }
}

fn has_window(id: u64, cx: &App) -> bool {
    let open = cx.windows();
    cx.global::<Profiles>()
        .windows
        .get(&id)
        .is_some_and(|windows| {
            windows
                .iter()
                .any(|window| open.contains(&(*window).into()))
        })
}

fn open_new(kind: WindowProfile, addresses: Vec<String>, cx: &mut App) -> io::Result<()> {
    if addresses.is_empty() {
        return new_browser_window(kind, cx);
    }
    let mut tabs = Tabs::default();
    for address in addresses {
        tabs.open(address);
    }
    let window = open_window_with_tabs(kind, tabs, cx)?;
    let _ = window.update(cx, |_, window, _| window.activate_window());
    Ok(())
}

pub(crate) fn early_action() -> Option<u8> {
    let args: Vec<String> = std::env::args_os()
        .skip(1)
        .map(|arg| arg.to_string_lossy().into_owned())
        .collect();
    let first = args.first()?;
    // A page command for the running Sid: it never starts a window.
    #[cfg(unix)]
    if crate::control::cli::COMMANDS.contains(&first.as_str()) {
        let data = match super::data_dir() {
            Ok(data) => data,
            Err(error) => {
                eprintln!("sid: {error}");
                return Some(crate::control::session::NOT_REACHABLE);
            }
        };
        return Some(crate::control::cli::run(first, &args[1..], &data));
    }
    // Packaging builds the official Tor into the app with this (`packaging/macos/bundle.py`).
    if first == "--install-tor" {
        return Some(super::tor::install_into(
            args.get(1).map(std::path::Path::new),
        ));
    }
    if args.len() > 1 {
        return None;
    }
    match first.as_str() {
        "--help" | "-h" => {
            println!(
                "Sid {}\n\nUsage: sid [URL ...]\n       sid --app=URL\n       sid {NEW_WINDOW} [URL ...]\n       sid {NEW_PRIVATE_WINDOW} [URL ...]\n       sid --version\n       sid --help\n\nOpen Settings: sid sid://settings",
                env!("CARGO_PKG_VERSION")
            );
            #[cfg(unix)]
            println!("\n{}", crate::control::cli::HELP);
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn private_window_wins_and_unknown_flags_are_skipped() {
        let args = ["--new-private-window", "--foo", "example.com", NEW_WINDOW];
        let launch = Launch::parse(args.map(String::from));
        assert_eq!(launch.window, Some(NewWindow::Private));
        assert_eq!(launch.addresses, [resolve_address("example.com")]);
        assert!(!launch.is_empty());
        assert!(Launch::parse(Vec::new()).is_empty());
    }

    #[cfg(not(target_os = "macos"))]
    #[test]
    fn a_file_of_the_computers_is_opened_and_never_searched_for() {
        let folder = tempfile::tempdir().expect("a folder");
        let file = folder.path().join("a page.html");
        std::fs::write(&file, "<p>hi").expect("a file");
        let launch = Launch::parse([file.to_string_lossy().into_owned()]);
        assert_eq!(launch.files, [file]);
        assert!(launch.addresses.is_empty());
        assert!(!launch.is_empty());
    }

    #[test]
    fn an_app_is_asked_for_by_its_address_and_the_profile_it_belongs_to() {
        let launch = Launch::parse(
            ["--app=https://mail.example.com/inbox", "--app-profile=3"].map(String::from),
        );
        assert_eq!(
            launch.app.as_deref(),
            Some("https://mail.example.com/inbox")
        );
        assert_eq!(launch.app_profile, Some(3));
        assert!(
            launch.addresses.is_empty(),
            "the address is the app's, not a tab's"
        );
        assert!(!launch.is_empty());
        // What is not a web address opens no app, and a profile that is no number is not one.
        let launch =
            Launch::parse(["--app=javascript:alert(1)", "--app-profile=x"].map(String::from));
        assert_eq!(launch.app, None);
        assert_eq!(launch.app_profile, None);
        assert!(launch.is_empty());
    }
}
