//! Self-update for packaged builds. A newer GitHub release is downloaded for this platform,
//! checked against the release's SHA256SUMS, unpacked, and swapped in once Sid has quit. The
//! checksums must carry a signature from the release key built into the app (`signature`), and
//! the copy an update replaces is kept beside the new one so Sid can go back to it (`rollback`).
//! Development builds carry no package marker, so they are never replaced.

mod helper;
mod record;
mod rollback;
mod signature;
#[cfg(test)]
mod tests;

pub(crate) use record::{Notice, Record};
pub(crate) use rollback::{previous_copy, roll_back_on_exit};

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

// Releases are published to their own public repository, `sid0709/sid-releases`, not to the
// source repository: that one is private, and an app that asks GitHub without signing in gets a
// 404 for a private repository's releases, which would read as "no release yet" forever.
pub(crate) const RELEASES_PAGE: &str = "https://github.com/sid0709/sid-releases/releases";
const LATEST_RELEASE: &str = "https://api.github.com/repos/sid0709/sid-releases/releases/latest";
const DOWNLOAD_PREFIX: &str = "https://github.com/sid0709/sid-releases/releases/download/";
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
/// How long a release's archive may take to arrive.
const ARCHIVE_TIME: Duration = Duration::from_secs(900);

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
pub(crate) struct Staged {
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
    let tag = release["tag_name"]
        .as_str()
        .ok_or("GitHub did not return a release version.")?;
    let version = Version::parse(tag.strip_prefix('v').unwrap_or(tag))
        .map_err(|_| "The published release has an invalid version.")?;
    if version <= current {
        return Ok(None);
    }
    Ok(Some(Available {
        version,
        package: package_for(&release),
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

/// What the helper does with the copy it replaces.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Swap {
    /// A newer copy goes in, and the one it replaces is kept beside it for going back.
    Install,
    /// The kept copy goes back in, and the one it replaces is deleted.
    GoBack,
}

fn swap_on_exit(
    installed: &Path,
    incoming: &Path,
    executable: &Path,
    swap: Swap,
) -> Result<(), String> {
    let folder = installed
        .parent()
        .ok_or("Sid could not find its install folder.")?;
    probe_writable(folder)?;
    let updates = updates_dir()?;
    fs::create_dir_all(&updates).map_err(|_| "Could not create the update folder.")?;
    let log = updates.join("update.log");
    let pid = std::process::id().to_string();

    let mut command = if cfg!(windows) {
        let script = updates.join("apply-update.ps1");
        fs::write(&script, helper::WINDOWS).map_err(|_| "Could not write the update helper.")?;
        let mut command = Command::new("powershell.exe");
        // An update leaves the copy it replaces beside the new one; going back does not.
        command.args(helper::windows_arguments(
            &script,
            &pid,
            installed,
            incoming,
            executable,
            &log,
            swap == Swap::Install,
        ));
        command
    } else {
        let script = updates.join("apply-update.sh");
        fs::write(&script, helper::posix()).map_err(|_| "Could not write the update helper.")?;
        let mut command = Command::new("/bin/sh");
        command
            .arg(&script)
            .arg(&pid)
            .arg(installed)
            .arg(incoming)
            .arg(executable)
            .arg(&log)
            .arg(match swap {
                Swap::Install => "keep",
                Swap::GoBack => "drop",
            });
        command
    };
    command
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null());
    detach(&mut command);
    command
        .spawn()
        .map(|_child| ())
        .map_err(|_| "Could not start the update helper.".into())
}

#[cfg(unix)]
fn detach(command: &mut Command) {
    use std::os::unix::process::CommandExt;
    // Keep the helper alive when Sid's terminal or process group goes away.
    command.process_group(0);
}

#[cfg(windows)]
fn detach(command: &mut Command) {
    use std::os::windows::process::CommandExt;
    const DETACHED_PROCESS: u32 = 0x0000_0008;
    const CREATE_NO_WINDOW: u32 = 0x0800_0000;
    command.creation_flags(DETACHED_PROCESS | CREATE_NO_WINDOW);
}

#[cfg(not(any(unix, windows)))]
fn detach(_command: &mut Command) {}

fn latest_release(agent: &ureq::Agent) -> Result<Option<Value>, String> {
    let mut response = match get(agent, LATEST_RELEASE, None)
        .header("Accept", "application/vnd.github+json")
        .call()
    {
        Ok(response) => response,
        Err(ureq::Error::StatusCode(404)) => return Ok(None),
        Err(_) => return Err("Could not check GitHub for a Sid update.".into()),
    };
    serde_json::from_reader::<_, Value>(
        response
            .body_mut()
            .with_config()
            .limit(MAX_TEXT_BYTES)
            .reader(),
    )
    .map(Some)
    .map_err(|_| "GitHub returned an invalid release.".into())
}

/// A request for `url` as Sid, over `agent`. The agent of a route follows no redirect
/// (`AppRoute::agent`) and GitHub answers the address of a release's file with one, so up to
/// `REDIRECTS` are followed for this request alone; `limit` is how long it may take, or the
/// agent's own time when there is none.
fn get(
    agent: &ureq::Agent,
    url: &str,
    limit: Option<Duration>,
) -> ureq::RequestBuilder<ureq::typestate::WithoutBody> {
    let mut config = agent.get(url).config().max_redirects(REDIRECTS);
    if let Some(limit) = limit {
        config = config.timeout_global(Some(limit));
    }
    config.build().header("User-Agent", "Sid")
}

fn package_for(release: &Value) -> Option<Package> {
    let (installed, executable) = installed_copy().ok()?;
    let archive = asset(release, &archive_name(env::consts::OS, env::consts::ARCH)?)?;
    let checksums = asset(release, CHECKSUMS)?;
    Some(Package {
        archive,
        checksums,
        signature: asset(release, signature::SIGNATURE_ASSET),
        installed,
        executable,
    })
}

/// The release asset called `name`, if it is served from this repository's releases.
fn asset(release: &Value, name: &str) -> Option<Asset> {
    release["assets"]
        .as_array()?
        .iter()
        .filter(|asset| asset["name"].as_str() == Some(name))
        .find_map(|found| {
            let url = found["browser_download_url"].as_str()?;
            url.starts_with(DOWNLOAD_PREFIX).then(|| Asset {
                name: name.to_owned(),
                url: url.to_owned(),
            })
        })
}

/// Archive names produced by `packaging/build.py`.
fn archive_name(os: &str, arch: &str) -> Option<String> {
    let arch = match arch {
        "aarch64" => "arm64",
        "x86_64" => "x86_64",
        _ => return None,
    };
    match os {
        "macos" => Some(format!("SID-macos-{arch}.zip")),
        "windows" => Some(format!("SID-windows-{arch}.zip")),
        "linux" => Some(format!("SID-linux-{arch}.tar.gz")),
        _ => None,
    }
}

/// The installed copy this process runs from, and the executable's path inside that copy.
fn installed_copy() -> Result<(PathBuf, PathBuf), String> {
    let executable = env::current_exe().map_err(|_| "Could not locate this Sid app.")?;
    let found: Option<PathBuf> = if cfg!(target_os = "macos") {
        executable
            .ancestors()
            .find(|path| path.extension().and_then(|ext| ext.to_str()) == Some("app"))
            .filter(|bundle| {
                bundle_string(bundle, "CFBundleIdentifier").as_deref() == Some(BUNDLE_ID)
            })
            .map(Path::to_path_buf)
    } else {
        executable
            .parent()
            .filter(|folder| folder.join(PACKAGE_MARKER).is_file())
            .map(Path::to_path_buf)
    };
    let installed = found.ok_or(
        "This copy of Sid was not installed from a release package, so it cannot update itself.",
    )?;
    let relative = executable
        .strip_prefix(&installed)
        .map_err(|_| "Sid could not find its executable in its install folder.")?
        .to_path_buf();
    Ok((installed, relative))
}

fn bundle_string(bundle: &Path, key: &str) -> Option<String> {
    let info = plist::Value::from_file(bundle.join("Contents/Info.plist"))
        .ok()?
        .into_dictionary()?;
    info.get(key)?.as_string().map(str::to_owned)
}

/// Checks an unpacked copy before it may replace the installed one.
fn verify_root(root: &Path, version: &Version, executable: &Path) -> Result<(), String> {
    if !root.join(executable).is_file() {
        return Err("The downloaded Sid update does not contain this app’s executable.".into());
    }
    let expected = version.to_string();
    if cfg!(target_os = "macos") {
        let identity_matches = bundle_string(root, "CFBundleIdentifier").as_deref()
            == Some(BUNDLE_ID)
            && bundle_string(root, "CFBundleShortVersionString").as_deref()
                == Some(expected.as_str());
        if !identity_matches {
            return Err("The downloaded Sid update is not the expected app.".into());
        }
        let signed = Command::new("/usr/bin/codesign")
            .args(["--verify", "--deep", "--strict"])
            .arg(root)
            .status()
            .is_ok_and(|status| status.success());
        if !signed {
            return Err("The downloaded Sid update failed its signature check.".into());
        }
    } else {
        let marker = fs::read_to_string(root.join(PACKAGE_MARKER)).unwrap_or_default();
        if marker.lines().next().map(str::trim) != Some(expected.as_str()) {
            return Err("The downloaded Sid update is not the expected version.".into());
        }
    }
    Ok(())
}

pub(crate) fn updates_dir() -> Result<PathBuf, String> {
    crate::app::data_dir()
        .map(|data| data.join("updates"))
        .map_err(|_| "Sid could not find its data folder.".into())
}

fn probe_writable(folder: &Path) -> Result<(), String> {
    let probe = folder.join(".sid-update-probe");
    let created = fs::File::create(&probe).map(drop);
    created
        .and_then(|()| fs::remove_file(&probe))
        .map_err(|_| {
            "Sid cannot replace its own folder here. Download the release from the releases page instead."
                .into()
        })
}

/// A small file of the release, called `what` in the messages, of at most `limit` bytes.
fn read_bytes(agent: &ureq::Agent, url: &str, limit: u64, what: &str) -> Result<Vec<u8>, String> {
    let mut response = get(agent, url, Some(SMALL_FILE_TIME))
        .call()
        .map_err(|_| format!("Could not download the {what}."))?;
    let mut bytes = Vec::new();
    response
        .body_mut()
        .with_config()
        .limit(limit)
        .reader()
        .read_to_end(&mut bytes)
        .map_err(|_| format!("The {what} could not be read."))?;
    Ok(bytes)
}

fn download_to(agent: &ureq::Agent, url: &str, path: &Path) -> Result<(), String> {
    let mut response = get(agent, url, Some(ARCHIVE_TIME))
        .call()
        .map_err(|_| "Could not download the Sid update.")?;
    let mut file = fs::File::create(path).map_err(|_| "Could not save the Sid update.")?;
    io::copy(
        &mut response
            .body_mut()
            .with_config()
            .limit(MAX_ARCHIVE_BYTES)
            .reader(),
        &mut file,
    )
    .map_err(|_| "The Sid update download failed or was too large.")?;
    Ok(())
}

/// Finds the expected digest in `sha256sum` output, which may use text or binary mode markers.
fn checksum_for(sums: &str, name: &str) -> Result<String, String> {
    sums.lines()
        .find_map(|line| {
            let mut parts = line.split_whitespace();
            let digest = parts.next()?;
            let file = parts.next()?.trim_start_matches('*');
            let well_formed =
                digest.len() == 64 && digest.bytes().all(|byte| byte.is_ascii_hexdigit());
            (file == name && well_formed).then(|| digest.to_ascii_lowercase())
        })
        .ok_or_else(|| format!("The release has no checksum for {name}."))
}

fn sha256_file(path: &Path) -> Result<String, String> {
    let mut file = fs::File::open(path).map_err(|_| "Could not read the downloaded update.")?;
    let mut context = Context::new(&SHA256);
    let mut buffer = vec![0; 64 * 1024];
    loop {
        let read = file
            .read(&mut buffer)
            .map_err(|_| "Could not read the downloaded update.")?;
        if read == 0 {
            break;
        }
        context.update(&buffer[..read]);
    }
    Ok(context
        .finish()
        .as_ref()
        .iter()
        .map(|byte| format!("{byte:02x}"))
        .collect())
}

fn extract(archive: &Path, destination: &Path) -> Result<(), String> {
    let status = match env::consts::OS {
        "macos" => Command::new("/usr/bin/ditto")
            .arg("-x")
            .arg("-k")
            .arg(archive)
            .arg(destination)
            .status(),
        "windows" => Command::new(windows_tar())
            .arg("-xf")
            .arg(archive)
            .arg("-C")
            .arg(destination)
            .status(),
        _ => Command::new("tar")
            .arg("-xzf")
            .arg(archive)
            .arg("-C")
            .arg(destination)
            .status(),
    };
    match status {
        Ok(status) if status.success() => Ok(()),
        _ => Err("The downloaded Sid update could not be unpacked.".into()),
    }
}

/// The system bsdtar reads zip archives. A GNU `tar` earlier on PATH, such as Git for Windows,
/// does not.
fn windows_tar() -> PathBuf {
    env::var_os("SystemRoot")
        .map_or_else(|| PathBuf::from(r"C:\Windows"), PathBuf::from)
        .join("System32")
        .join("tar.exe")
}

fn only_entry(folder: &Path) -> Result<PathBuf, String> {
    let mut entries = fs::read_dir(folder)
        .map_err(|_| "Could not read the unpacked update.")?
        .filter_map(Result::ok);
    let entry = entries
        .next()
        .ok_or("The downloaded Sid update is empty.")?;
    let is_folder = entry.file_type().is_ok_and(|kind| kind.is_dir());
    if entries.next().is_some() || !is_folder {
        return Err("The downloaded Sid update has an unexpected layout.".into());
    }
    Ok(entry.path())
}
