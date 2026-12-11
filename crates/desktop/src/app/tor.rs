//! Tor for the windows that use it. A Tor window is a private window whose pages go out through Tor
//! and nowhere else. This is not Tor Browser: Tor carries the window's traffic and looks up its
//! names, and the window does nothing about what a browser gives away about itself.
//!
//! One Tor serves every Tor window. It starts with the first of them and stops, cleanly, when the
//! last one closes. Until Tor can carry traffic the windows have no way out at all (the engine keeps
//! their route closed), so nothing a Tor window loads can leave this computer any other way.
//!
//! Tor itself is a `tor` found on this computer, or the official Tor Expert Bundle that the person
//! allowed Sid to download: its file list is signed by the Tor Project, and nothing is installed
//! that does not pass that check (`tor_host::release`).

use std::{
    path::{Path, PathBuf},
    sync::{Mutex, mpsc},
    time::{Duration, SystemTime, UNIX_EPOCH},
};

use gpui::{App, Global, Timer};
use tor_host::{Phase, Tor, bundle, discover, release};

use super::{Profiles, WindowProfile, new_browser_window, open_browser};
use crate::{
    locale::{phrase, t},
    window::BrowserWindow,
};

/// How often Tor's state is looked at.
const TICK: Duration = Duration::from_millis(300);
/// The folder of Tor's own state, in the app's data folder.
const DATA_FOLDER: &str = "tor-data";
/// The folder Sid's own copies of Tor are installed in.
const BUNDLES_FOLDER: &str = "tor";

mod check;
mod copies;
mod install;
pub(crate) mod stage;

pub(crate) use check::{CHECK_PAGE, Check};
#[cfg(test)]
use copies::own_copies;
use copies::{built_in_folder, runnable_copies};
pub(crate) use install::install_into;
use install::{Step, install};

/// Where Tor stands, as the pages and the bar show it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) enum Status {
    /// Not running.
    Off,
    Starting,
    Connecting {
        percent: u8,
        /// What Tor says it is doing, in English.
        summary: String,
    },
    Ready,
    /// Tor stopped or could not start. What is said is Tor's own.
    Failed(String),
}

/// The download of Tor, as the page shows it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) enum Install {
    Idle,
    Working(&'static str),
    Failed(String),
    /// Installed: its version.
    Done(String),
}

/// What the Settings page and the Tor window's bar show.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct View {
    /// The `tor` Sid would use: where, and which version.
    pub found: Option<(String, String)>,
    pub status: Status,
    pub install: Install,
    /// Whether the Tor Project makes a bundle for this computer.
    pub supported: bool,
    /// Whether the `tor` Sid would use is the one built into the app.
    pub built_in: bool,
    /// What the Tor Project's check service saw of the Tor windows' way out.
    pub check: Check,
}

static PUBLISHED: Mutex<View> = Mutex::new(View {
    found: None,
    status: Status::Off,
    install: Install::Idle,
    supported: false,
    built_in: false,
    check: Check::Idle,
});

/// What the pages show now.
pub(crate) fn published() -> View {
    PUBLISHED
        .lock()
        .unwrap_or_else(|error| error.into_inner())
        .clone()
}

fn publish(change: impl FnOnce(&mut View)) {
    change(&mut PUBLISHED.lock().unwrap_or_else(|error| error.into_inner()));
}

/// What the Settings page asks of the app.
#[derive(Debug, PartialEq, Eq)]
pub(crate) enum Action {
    /// A new Tor window.
    Open,
    /// Download the Tor Expert Bundle, check it and install it. The person agreed on the page.
    Install,
    /// Start Tor again after it stopped.
    Retry,
    /// Ask the Tor Project's check service again, through Tor.
    Check,
}

struct TorHost {
    process: Option<Tor>,
    /// The port the windows are routed to now.
    routed: Option<u16>,
    install: Option<mpsc::Receiver<Step>>,
    /// The check of the way out, while it is asked.
    check: Option<mpsc::Receiver<Check>>,
}

impl Global for TorHost {}

pub(super) fn start(cx: &mut App) {
    cx.set_global(TorHost {
        process: None,
        routed: None,
        install: None,
        check: None,
    });
    publish(|view| view.supported = release::Target::current().is_some());
    refresh_found(cx);
    cx.spawn(async move |cx| {
        loop {
            Timer::after(TICK).await;
            if cx.update(tick).is_err() {
                break;
            }
        }
    })
    .detach();
}

fn root(cx: &App) -> PathBuf {
    cx.global::<Profiles>().root.clone()
}

fn refresh_found(cx: &App) {
    let found = discover::find(&runnable_copies(&root(cx)));
    let built_in = found.as_ref().is_some_and(|found| {
        built_in_folder().is_some_and(|folder| found.path.starts_with(folder))
    });
    let found = found.map(|found| {
        (
            found.path.display().to_string(),
            format!(
                "{}.{}.{}",
                found.version.0, found.version.1, found.version.2
            ),
        )
    });
    publish(|view| {
        view.found = found;
        view.built_in = built_in;
    });
}

fn now() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |since| since.as_secs())
}

fn tor_windows(cx: &App) -> usize {
    cx.windows()
        .into_iter()
        .filter_map(|window| window.downcast::<BrowserWindow>())
        .filter(|window| {
            window
                .read(cx)
                .is_ok_and(|browser| matches!(browser.kind, WindowProfile::Tor))
        })
        .count()
}

/// Looks at Tor, the download and the windows: routes the windows once Tor is ready, closes the
/// way out when it is not, and stops Tor when the last Tor window is gone.
fn tick(cx: &mut App) {
    let before = published();
    let runtime = cx.global::<Profiles>().runtime.clone();
    let windows = tor_windows(cx);
    let mut installed = None;
    {
        let host = cx.global_mut::<TorHost>();
        if let Some(receiver) = &host.install {
            while let Ok(step) = receiver.try_recv() {
                match step {
                    Step::Note(note) => publish(|view| view.install = Install::Working(note)),
                    Step::Done(Ok(version)) => {
                        installed = Some(version.clone());
                        publish(|view| {
                            view.install = Install::Done(version);
                            // "No Tor to start" is no longer so.
                            if matches!(view.status, Status::Failed(_)) {
                                view.status = Status::Off;
                            }
                        });
                    }
                    Step::Done(Err(why)) => publish(|view| view.install = Install::Failed(why)),
                }
            }
            if installed.is_some() || !matches!(published().install, Install::Working(_)) {
                host.install = None;
            }
        }
        if windows == 0 && host.process.is_some() {
            // The last Tor window closed: Tor stops, and the way out stays closed.
            if let Some(mut tor) = host.process.take() {
                tor.shutdown();
            }
            host.routed = None;
            host.check = None;
            runtime.set_tor_route(None);
            publish(|view| {
                view.status = Status::Off;
                view.check = Check::Idle;
            });
        }
        if let Some(tor) = &mut host.process {
            let (status, port) = match tor.poll() {
                Phase::Starting => (Status::Starting, None),
                Phase::Bootstrapping(progress) => (
                    Status::Connecting {
                        percent: progress.percent,
                        summary: progress.summary.clone(),
                    },
                    None,
                ),
                Phase::Ready { socks_port } => (Status::Ready, Some(*socks_port)),
                Phase::Failed(why) => (Status::Failed(why.clone()), None),
            };
            if host.routed != port {
                host.routed = port;
                runtime.set_tor_route(port);
                // Once Tor can carry traffic, the way out is checked at once to go through it.
                host.check = port.map(check::start);
                publish(|view| {
                    view.check = if port.is_some() {
                        Check::Checking
                    } else {
                        Check::Idle
                    };
                });
            }
            let failed = matches!(status, Status::Failed(_));
            publish(|view| view.status = status);
            if failed {
                host.process = None;
            }
        }
        if let Some(receiver) = &host.check
            && let Ok(result) = receiver.try_recv()
        {
            host.check = None;
            publish(|view| view.check = result);
        }
    }
    if installed.is_some() {
        refresh_found(cx);
    }
    if published() != before {
        show_changes(cx);
    }
}

/// The bar of each Tor window and Settings > Tor show what changed.
fn show_changes(cx: &mut App) {
    for window in cx
        .windows()
        .into_iter()
        .filter_map(|window| window.downcast::<BrowserWindow>())
    {
        let _ = window.update(cx, |browser, _, cx| browser.tor_changed(cx));
    }
}

/// Makes sure Tor runs, for a window about to open. Why not, in words, when it cannot.
fn ensure_running(cx: &mut App) -> Result<(), String> {
    if cx.global::<TorHost>().process.is_some() {
        return Ok(());
    }
    let root = root(cx);
    let own = runnable_copies(&root);
    let found = discover::find(&own).ok_or_else(|| {
        if own.is_empty() {
            t("Sid has no copy of Tor to start.").to_owned()
        } else {
            t("Sid's copy of Tor does not run on this computer.").to_owned()
        }
    })?;
    // A bundle's geoip files are beside its program.
    let geoip = found
        .path
        .parent()
        .and_then(Path::parent)
        .and_then(bundle::installed_in);
    let data = root.join(DATA_FOLDER);
    let tor = Tor::start(
        &found.path,
        &data,
        geoip.as_ref().and_then(|bundle| bundle.geoip.as_deref()),
        geoip.as_ref().and_then(|bundle| bundle.geoip6.as_deref()),
    )
    .map_err(|error| phrase("Tor could not be started: {}", &[&error]))?;
    let runtime = cx.global::<Profiles>().runtime.clone();
    // Closed, until Tor says it can carry traffic.
    runtime.set_tor_route(None);
    let host = cx.global_mut::<TorHost>();
    host.process = Some(tor);
    host.routed = None;
    publish(|view| view.status = Status::Starting);
    Ok(())
}

/// A new Tor window. When there is no Tor to start, the page that offers to download one opens.
pub(crate) fn open_window(cx: &mut App) {
    let policy = cx.global::<super::RuntimeSettings>().policy();
    if !policy.policy.allows_incognito() {
        return;
    }
    refresh_found(cx);
    match ensure_running(cx) {
        Ok(()) => {
            if let Err(error) = new_browser_window(WindowProfile::Tor, cx) {
                eprintln!("Sid: could not open a Tor window: {error}");
            }
        }
        Err(why) => {
            publish(|view| view.status = Status::Failed(why));
            let last_used = super::directory(cx).last_used;
            let _ = open_browser(Some(last_used), vec!["sid://settings/tor".into()], cx);
        }
    }
}

/// What the Settings page asked.
pub(crate) fn act(action: Action, cx: &mut App) {
    match action {
        Action::Open => open_window(cx),
        Action::Retry => {
            cx.global_mut::<TorHost>().process = None;
            publish(|view| view.status = Status::Off);
            if let Err(why) = ensure_running(cx) {
                publish(|view| view.status = Status::Failed(why));
            }
        }
        Action::Install => install(cx),
        Action::Check => {
            let host = cx.global_mut::<TorHost>();
            if let Some(port) = host.routed {
                host.check = Some(check::start(port));
                publish(|view| view.check = Check::Checking);
                show_changes(cx);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_published_view_starts_empty_and_changes_one_part_at_a_time() {
        publish(|view| {
            view.status = Status::Connecting {
                percent: 40,
                summary: "Loading relay descriptors".into(),
            };
        });
        let view = published();
        assert!(matches!(
            view.status,
            Status::Connecting { percent: 40, .. }
        ));
        publish(|view| view.status = Status::Off);
        assert_eq!(published().status, Status::Off);
    }

    #[test]
    fn sids_own_copies_are_listed_newest_first_and_only_whole_ones() {
        let root = tempfile::tempdir().unwrap();
        let name = if cfg!(windows) { "tor.exe" } else { "tor" };
        for version in ["15.0.9", "16.0.10", "16.0.3"] {
            let folder = root.path().join(BUNDLES_FOLDER).join(version).join("tor");
            std::fs::create_dir_all(&folder).unwrap();
            std::fs::write(folder.join(name), b"x").unwrap();
        }
        // A folder that is not a version, and one with no program.
        std::fs::create_dir_all(root.path().join(BUNDLES_FOLDER).join(".installing-16.0.4"))
            .unwrap();
        std::fs::create_dir_all(root.path().join(BUNDLES_FOLDER).join("16.0.5")).unwrap();
        let copies = own_copies(root.path());
        let versions: Vec<String> = copies
            .iter()
            .map(|path| {
                path.parent()
                    .and_then(Path::parent)
                    .and_then(Path::file_name)
                    .unwrap()
                    .to_string_lossy()
                    .into_owned()
            })
            .collect();
        assert_eq!(versions, ["16.0.10", "16.0.3", "15.0.9"]);
        assert!(own_copies(&root.path().join("nothing")).is_empty());
    }
}
