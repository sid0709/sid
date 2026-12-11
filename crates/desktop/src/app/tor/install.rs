//! The download of the official Tor Expert Bundle: the newest stable release, checked against the
//! Tor Project's signed list of hashes, then unpacked into a folder of Sid's own.

use std::{io::Read as _, path::Path, sync::mpsc, thread, time::Duration};

use gpui::App;
use tor_host::{bundle, discover, release};

use super::{BUNDLES_FOLDER, Install, TorHost, now, publish, root};
use crate::locale::{phrase, t};

/// One message of the download's thread.
pub(super) enum Step {
    Note(&'static str),
    Done(Result<String, String>),
}

/// Downloads the bundle on a thread of its own and installs it when it passes the check.
pub(super) fn install(cx: &mut App) {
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

/// `sid --install-tor <folder>`: what packaging runs to build Tor into the app. The same download
/// and check as Settings > Tor Window, into `folder`, with no window: what it does is said on the
/// standard error, and the version it installed on the standard output.
pub(crate) fn install_into(folder: Option<&Path>) -> u8 {
    let Some(folder) = folder else {
        eprintln!("usage: sid --install-tor <folder>");
        return 2;
    };
    let Some(target) = release::Target::current() else {
        eprintln!(
            "sid: {}",
            t("The Tor Project makes no bundle for this computer.")
        );
        return 1;
    };
    let (send, notes) = mpsc::channel();
    let said = thread::spawn(move || {
        for step in notes {
            if let Step::Note(note) = step {
                eprintln!("sid: {note}…");
            }
        }
    });
    let result = download_and_install(folder, target, &send);
    drop(send);
    let _ = said.join();
    match result {
        Ok(version) => {
            println!("{version}");
            0
        }
        Err(why) => {
            eprintln!("sid: {why}");
            1
        }
    }
}
