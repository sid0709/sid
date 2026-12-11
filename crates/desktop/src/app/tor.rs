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
    io::Read as _,
    path::{Path, PathBuf},
    sync::{Mutex, mpsc},
    thread,
    time::{Duration, SystemTime, UNIX_EPOCH},
};

use gpui::{App, Global, Timer};
use tor_host::{Phase, Tor, bundle, codesign, discover, release};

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
}

static PUBLISHED: Mutex<View> = Mutex::new(View {
    found: None,
    status: Status::Off,
    install: Install::Idle,
    supported: false,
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
}

/// One message of the download's thread.
enum Step {
    Note(&'static str),
    Done(Result<String, String>),
}

struct TorHost {
    process: Option<Tor>,
    /// The port the windows are routed to now.
    routed: Option<u16>,
    install: Option<mpsc::Receiver<Step>>,
}

impl Global for TorHost {}

pub(super) fn start(cx: &mut App) {
    cx.set_global(TorHost {
        process: None,
        routed: None,
        install: None,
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

/// The programs of the copies Sid installed, the newest first.
fn own_copies(root: &Path) -> Vec<PathBuf> {
    let Ok(entries) = std::fs::read_dir(root.join(BUNDLES_FOLDER)) else {
        return Vec::new();
    };
    let mut versions: Vec<(Vec<u32>, PathBuf)> = entries
        .flatten()
        .filter_map(|entry| {
            let name = entry.file_name().into_string().ok()?;
            Some((release::parse_version(&name)?, entry.path()))
        })
        .collect();
    versions.sort_by(|a, b| b.0.cmp(&a.0));
    versions
        .into_iter()
        .filter_map(|(_, folder)| bundle::installed_in(&folder))
        .map(|installed| installed.tor)
        .collect()
}

/// Sid's own copies, each made runnable on this computer the first time a run of Sid sees it: on a
/// Mac the bundle's `tor` does not run as it comes (`tor_host::codesign`), and copies installed by
/// an earlier Sid were never signed again.
fn runnable_copies(root: &Path) -> Vec<PathBuf> {
    static PREPARED: Mutex<Vec<PathBuf>> = Mutex::new(Vec::new());
    let copies = own_copies(root);
    let mut prepared = PREPARED.lock().unwrap_or_else(|error| error.into_inner());
    for program in &copies {
        if prepared.contains(program) {
            continue;
        }
        prepared.push(program.clone());
        if let Err(error) = codesign::prepare(program) {
            eprintln!("Sid: Tor at {} could not be made to run: {error}", program.display());
        }
    }
    copies
}

fn refresh_found(cx: &App) {
    let found = discover::find(&runnable_copies(&root(cx))).map(|found| {
        (
            found.path.display().to_string(),
            format!(
                "{}.{}.{}",
                found.version.0, found.version.1, found.version.2
            ),
        )
    });
    publish(|view| view.found = found);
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
            runtime.set_tor_route(None);
            publish(|view| view.status = Status::Off);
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
            }
            let failed = matches!(status, Status::Failed(_));
            publish(|view| view.status = status);
            if failed {
                host.process = None;
            }
        }
    }
    if installed.is_some() {
        refresh_found(cx);
    }
    if published() != before {
        // The bar of each Tor window and Settings > Tor show it.
        for window in cx
            .windows()
            .into_iter()
            .filter_map(|window| window.downcast::<BrowserWindow>())
        {
            let _ = window.update(cx, |browser, _, cx| browser.tor_changed(cx));
        }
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
    }
}

/// Downloads the bundle on a thread of its own and installs it when it passes the check.
fn install(cx: &mut App) {
    let host = cx.global_mut::<TorHost>();
    if host.install.is_some() {
        return;
    }
    let Some(target) = release::Target::current() else {
        publish(|view| {
            view.install =
                Install::Failed(t("The Tor Project makes no bundle for this computer.").into());
        });
        return;
    };
    let (send, receive) = mpsc::channel();
    host.install = Some(receive);
    publish(|view| view.install = Install::Working(t("Looking for the newest release")));
    let folder = root(cx).join(BUNDLES_FOLDER);
    thread::spawn(move || {
        let result = download_and_install(&folder, target, &send);
        let _ = send.send(Step::Done(result));
    });
}

fn fetch(agent: &ureq::Agent, url: &str, limit: u64) -> Result<Vec<u8>, String> {
    let mut response = agent
        .get(url)
        .call()
        .map_err(|error| phrase("{} could not be fetched: {}", &[&url, &error]))?;
    let mut bytes = Vec::new();
    response
        .body_mut()
        .with_config()
        .limit(limit)
        .reader()
        .read_to_end(&mut bytes)
        .map_err(|error| phrase("{} could not be read: {}", &[&url, &error]))?;
    Ok(bytes)
}

fn download_and_install(
    folder: &Path,
    target: release::Target,
    send: &mpsc::Sender<Step>,
) -> Result<String, String> {
    let agent: ureq::Agent = ureq::Agent::config_builder()
        .timeout_global(Some(Duration::from_secs(180)))
        .max_redirects(3)
        .build()
        .into();
    let listing = fetch(&agent, &format!("{}/", release::BASE_URL), 2 * 1024 * 1024)?;
    let version = release::latest_stable(&String::from_utf8_lossy(&listing))
        .ok_or_else(|| t("No stable release of Tor was found.").to_owned())?;
    let urls = release::urls(release::BASE_URL, &version, target)
        .ok_or_else(|| t("No stable release of Tor was found.").to_owned())?;
    let _ = send.send(Step::Note(t("Downloading Tor")));
    let bytes = fetch(&agent, &urls.bundle, release::MAX_BUNDLE_BYTES as u64)?;
    let sums = fetch(&agent, &urls.sums, 1024 * 1024)?;
    let signature = fetch(&agent, &urls.sums_signature, 64 * 1024)?;
    let key = fetch(&agent, release::KEY_URL, 256 * 1024)?;
    let _ = send.send(Step::Note(t("Checking the signature")));
    let text = |bytes: &[u8]| String::from_utf8_lossy(bytes).into_owned();
    release::check(
        &text(&sums),
        &text(&signature),
        &text(&key),
        &urls.name,
        &bytes,
        now(),
    )
    .map_err(|error| {
        phrase(
            "The download did not pass the check, so it was not installed. ({})",
            &[&error],
        )
    })?;
    let _ = send.send(Step::Note(t("Installing")));
    let installed = bundle::install(&bytes, &folder.join(&version))
        .map_err(|error| phrase("The download could not be installed: {}", &[&error]))?;
    if discover::version_of(&installed.tor).is_none() {
        return Err(t("Tor was installed but does not run on this computer.").to_owned());
    }
    Ok(version)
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
