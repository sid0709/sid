//! Self-update for packaged builds. A newer release published on Sid's download server
//! (`helpmesid.com/downloads/`, whose `latest.json` names the newest version) is downloaded for
//! this platform, checked against the release's SHA256SUMS, unpacked, and swapped in once Sid has
//! quit. The checksums must carry a signature from the release key built into the app
//! (`signature`), and the copy an update replaces is kept beside the new one so Sid can go back
//! to it (`rollback`). A profile that keeps updates automatic (the default) has all of this done
//! in the background and the swap made when Sid quits, without a window or a question (`stage`).
//! Development builds carry no package marker, so they are never replaced.

mod helper;
mod record;
mod rollback;
mod signature;
mod stage;
#[cfg(test)]
mod tests;
#[cfg(all(test, windows))]
mod windows_swap_tests;

mod install;
mod release;

#[cfg(windows)]
pub(crate) use install::leave_install_folder;
pub(crate) use install::updates_dir;
use install::{
    Swap, bundle_string, extract, installed_copy, only_entry, probe_writable, swap_on_exit,
    swap_scheduled, verify_root,
};
pub(crate) use record::{Notice, Record};
#[cfg(test)]
use release::{archive_name, asset, get};
use release::{checksum_for, download_to, latest_release, package_for, read_bytes, sha256_file};
pub(crate) use rollback::{previous_copy, roll_back_on_exit};
pub(crate) use stage::{Refreshed, allow_quiet_swap, apply_on_exit, ready_version, refresh};

use std::{
    env, fs,
    io::{self, Read},
    path::{Path, PathBuf},
    process::{Command, Stdio},
    time::Duration,
};

use ring::digest::{Context, SHA256};
use semver::Version;
use serde_json::Value;

// Releases are published on Sid's own site: `latest.json` names the newest version, and the files
// of a release (the archive for each platform, `SHA256SUMS` and `SHA256SUMS.sig`) sit beside it
// under their fixed names, so nothing the feed says picks an address. The checksums are believed
// only once the release key has signed them, so the server is trusted to name a version and to
// serve files, not for what the files hold.
pub(crate) const RELEASES_PAGE: &str = "https://helpmesid.com/";
const LATEST_RELEASE: &str = "https://helpmesid.com/downloads/latest.json";
const DOWNLOAD_PREFIX: &str = "https://helpmesid.com/downloads/";
const CHECKSUMS: &str = "SHA256SUMS";
const PACKAGE_MARKER: &str = ".sid-package";
const BUNDLE_ID: &str = "org.sid.browser";
const MAX_TEXT_BYTES: u64 = 1_000_000;
const MAX_ARCHIVE_BYTES: u64 = 1 << 30;
/// How many redirects a request for a release's file follows: GitHub answers the address of a
/// release asset with one, to the storage the file is served from.
const REDIRECTS: u32 = 5;
/// How long the small files of a release (its checksums and their signature) may take to arrive.
const SMALL_FILE_TIME: Duration = Duration::from_secs(30);
/// How long a release's archive may take to arrive: a background update is no one's wait, and a
/// slow line should still get there.
const ARCHIVE_TIME: Duration = Duration::from_secs(3_600);

/// A newer release. `package` is set only when this running copy can be replaced in place.
pub(crate) struct Available {
    pub(crate) version: Version,
    package: Option<Package>,
}

impl Available {
    pub(crate) fn can_install(&self) -> bool {
        self.package.is_some()
    }
}

/// This build's version.
pub(crate) fn current_version() -> Option<Version> {
    Version::parse(env!("CARGO_PKG_VERSION")).ok()
}

/// Whether this build checks release signatures, which it does when it was made with the release
/// key. Without it an update is checked against its published checksums only.
pub(crate) fn signatures_checked() -> bool {
    signature::embedded_key().is_some()
}

/// A verified copy, unpacked and ready to replace the installed one.
#[derive(Clone)]
pub(crate) struct Staged {
    version: Version,
    root: PathBuf,
    installed: PathBuf,
    executable: PathBuf,
}

struct Package {
    archive: Asset,
    checksums: Asset,
    /// `SHA256SUMS.sig`, when the release has one.
    signature: Option<Asset>,
    installed: PathBuf,
    executable: PathBuf,
}

struct Asset {
    name: String,
    url: String,
}

/// Looks for a published release newer than this build, over `agent`: a check goes out the way
/// the profile's pages do (`AppRoute::agent`), whether a person asked for it in About or a
/// profile's background check did. `Ok(None)` means this build is current or no release has been
/// published yet.
pub(crate) fn check_with(agent: &ureq::Agent) -> Result<Option<Available>, String> {
    let current = current_version().ok_or("Could not read this build’s version.")?;
    let Some(release) = latest_release(agent)? else {
        return Ok(None);
    };
    let version = release::feed_version(&release)?;
    if version <= current {
        return Ok(None);
    }
    Ok(Some(Available {
        version,
        package: package_for(),
    }))
}

/// Downloads this platform's archive over `agent`, which goes out the way the profile's pages do,
/// checks the release checksums against the release key and the archive against the checksums,
/// and unpacks it.
pub(crate) fn download(update: &Available, agent: &ureq::Agent) -> Result<Staged, String> {
    let package = update
        .package
        .as_ref()
        .ok_or("This copy of Sid cannot be updated in place.")?;
    // A background update may have fetched it already.
    if let Some(staged) = stage::staged_version(&update.version) {
        return Ok(staged);
    }
    // The checksums are believed only once the release key has signed them.
    let sums = signed_checksums(agent, package, signature::embedded_key())?;
    let expected = checksum_for(&sums, &package.archive.name)?;
    let base = updates_dir()?.join(update.version.to_string());
    if base.exists() {
        fs::remove_dir_all(&base).map_err(|_| "Could not clear an earlier update download.")?;
    }
    fs::create_dir_all(&base).map_err(|_| "Could not create the update folder.")?;
    let archive = base.join(&package.archive.name);
    download_to(agent, &package.archive.url, &archive)?;
    if sha256_file(&archive)? != expected {
        let _ = fs::remove_file(&archive);
        return Err(
            "The downloaded Sid update did not match its published checksum and was discarded."
                .into(),
        );
    }

    let unpacked = base.join("unpacked");
    fs::create_dir_all(&unpacked).map_err(|_| "Could not create the unpack folder.")?;
    extract(&archive, &unpacked)?;
    let root = only_entry(&unpacked)?;
    verify_root(&root, &update.version, &package.executable)?;
    let staged = base.join("app");
    fs::rename(&root, &staged).map_err(|_| "Could not stage the Sid update.")?;
    let _ = fs::remove_dir_all(&unpacked);
    let _ = fs::remove_file(&archive);
    Ok(Staged {
        root: staged,
        installed: package.installed.clone(),
        executable: package.executable.clone(),
        version: update.version.clone(),
    })
}

/// The release's `SHA256SUMS`, once its signature has been checked against `key`, which is the
/// one built into this app. A build without a key takes the checksums as it always did.
fn signed_checksums(
    agent: &ureq::Agent,
    package: &Package,
    key: Option<&str>,
) -> Result<String, String> {
    let sums = read_bytes(
        agent,
        &package.checksums.url,
        MAX_TEXT_BYTES,
        "Sid release checksums",
    )?;
    let signature = package
        .signature
        .as_ref()
        .map(|asset| {
            read_bytes(
                agent,
                &asset.url,
                signature::MAX_SIGNATURE_BYTES,
                "Sid release signature",
            )
        })
        .transpose()?;
    believe(sums, signature.as_deref(), key)
}

/// `sums` as text, once `signature` has been checked against `key`. Without a key there is
/// nothing to check against.
fn believe(sums: Vec<u8>, signature: Option<&[u8]>, key: Option<&str>) -> Result<String, String> {
    signature::check(key, &sums, signature).map_err(signature::Refusal::message)?;
    String::from_utf8(sums).map_err(|_| "The Sid release checksums are invalid.".into())
}

/// Starts a helper that waits for this process to exit, swaps the installed copy, and starts Sid
/// again. The caller quits Sid after this returns `Ok`. The copy it replaces stays beside the
/// new one (on every system), so that Settings > About can offer to go back to it.
pub(crate) fn install_on_exit(staged: &Staged) -> Result<(), String> {
    swap_on_exit(
        &staged.installed,
        &staged.root,
        &staged.executable,
        Swap::Install,
    )
}
