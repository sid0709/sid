//! Updates that need no one: a newer release is looked for, fetched, checked and unpacked in the
//! background (`refresh`), kept in `updates/<version>/app`, and put in place by the helper once
//! Sid quits, without starting it again (`apply_on_exit`), as Chrome does. Everything an update
//! must pass to be installed by hand is passed here too: the signed checksums, the archive's
//! checksum and the unpacked copy's identity and code signature. Only a build made with the
//! release key does any of it: what Sid installs without asking must have been signed by Sid, and
//! a development build (whose bundle looks like an install too) must never replace itself.

use std::sync::{
    Mutex,
    atomic::{AtomicBool, Ordering},
};

use super::*;

/// The newest copy fetched and checked, waiting for Sid to quit.
static READY: Mutex<Option<Staged>> = Mutex::new(None);
/// Some profile of this run keeps updates automatic, so quitting may put a copy in place.
static WANTED: AtomicBool = AtomicBool::new(false);

/// What a background look found.
#[derive(Debug, Default, PartialEq, Eq)]
pub(crate) struct Refreshed {
    /// The newest published version, when newer than this build.
    pub(crate) newest: Option<Version>,
    /// That version, when its copy is fetched, checked and waiting for Sid to quit.
    pub(crate) ready: Option<Version>,
    /// Why the copy could not be fetched, when it could not.
    pub(crate) failed: Option<String>,
}

/// Looks for a newer release over `agent` and, when one can be installed over this copy, fetches
/// it. `Err` is a look that got no answer; a fetch that went wrong is `failed` in the answer, as
/// the look itself was answered. A build without the release key only looks.
pub(crate) fn refresh(agent: &ureq::Agent) -> Result<Refreshed, String> {
    let Some(available) = check_with(agent)? else {
        return Ok(Refreshed::default());
    };
    let mut found = Refreshed {
        newest: Some(available.version.clone()),
        ..Refreshed::default()
    };
    if !available.can_install() || !signatures_checked() {
        return Ok(found);
    }
    if let Some(staged) = staged_version(&available.version) {
        found.ready = Some(staged.version.clone());
        remember(staged);
        return Ok(found);
    }
    // A folder Sid cannot write to (an install by another user) would only waste the download.
    if let Some(folder) = installed_copy()
        .ok()
        .and_then(|(copy, _)| copy.parent().map(Path::to_path_buf))
        && let Err(error) = probe_writable(&folder)
    {
        found.failed = Some(error);
        return Ok(found);
    }
    match download(&available, agent) {
        Ok(staged) => {
            if let Ok(folder) = updates_dir() {
                tidy(&folder, Some(&staged.version));
            }
            found.ready = Some(staged.version.clone());
            remember(staged);
        }
        Err(error) => found.failed = Some(error),
    }
    Ok(found)
}

/// At launch: the copy an earlier run fetched, when one is waiting and still passes its checks.
/// Copies of versions that are no longer newer than this one are deleted.
pub(crate) fn ready_version() -> Option<Version> {
    if !signatures_checked() {
        return None;
    }
    let staged = staged_newer(None)?;
    let version = staged.version.clone();
    remember(staged);
    Some(version)
}

/// Whether quitting may put a waiting copy in place: some profile keeps updates automatic.
pub(crate) fn allow_quiet_swap(wanted: bool) {
    WANTED.store(wanted, Ordering::SeqCst);
}

/// Called as Sid finishes quitting: hands the waiting copy to the helper that swaps it in once
/// this process is gone, and starts nothing. It does nothing when no profile wants it, when an
/// update or a way back was already chosen by hand, or when nothing is waiting.
pub(crate) fn apply_on_exit() {
    if !WANTED.load(Ordering::SeqCst) || swap_scheduled() || !signatures_checked() {
        return;
    }
    let Some(staged) = READY.lock().ok().and_then(|ready| ready.clone()) else {
        return;
    };
    if !staged.root.is_dir() {
        return;
    }
    if let Err(error) = swap_on_exit(
        &staged.installed,
        &staged.root,
        &staged.executable,
        Swap::Quiet,
    ) {
        eprintln!("Sid: could not put the update in place: {error}");
    } else {
        eprintln!(
            "Sid: update {} goes in place now that Sid has quit.",
            staged.version
        );
    }
}

fn remember(staged: Staged) {
    if let Ok(mut ready) = READY.lock() {
        *ready = Some(staged);
    }
}

/// The checked copy of exactly `version`, when an earlier fetch left one.
pub(super) fn staged_version(version: &Version) -> Option<Staged> {
    staged_newer(Some(version))
}

fn staged_newer(only: Option<&Version>) -> Option<Staged> {
    let (installed, executable) = installed_copy().ok()?;
    let current = current_version()?;
    let folder = updates_dir().ok()?;
    let found = find_staged(&folder, &current, only, |root, version| {
        verify_root(root, version, &executable).is_ok()
    });
    match (&found, only) {
        (Some((version, _)), _) => tidy(&folder, Some(version)),
        // Nothing waits: what earlier updates left behind (empty folders, since their copy was
        // moved into place) goes too.
        (None, None) => tidy(&folder, None),
        (None, Some(_)) => {}
    }
    let (version, root) = found?;
    Some(Staged {
        version,
        root,
        installed,
        executable,
    })
}

/// The newest `<folder>/<version>/app` that is newer than `current` (and is `only`, when given)
/// and that `checked` accepts.
fn find_staged(
    folder: &Path,
    current: &Version,
    only: Option<&Version>,
    checked: impl Fn(&Path, &Version) -> bool,
) -> Option<(Version, PathBuf)> {
    let mut found: Option<(Version, PathBuf)> = None;
    for entry in fs::read_dir(folder).ok()?.flatten() {
        let Some(version) = entry
            .file_name()
            .to_str()
            .and_then(|name| Version::parse(name).ok())
        else {
            continue;
        };
        let root = entry.path().join("app");
        let newer = version > *current;
        let wanted = only.is_none_or(|only| *only == version);
        let better = found.as_ref().is_none_or(|(best, _)| version > *best);
        if newer && wanted && better && root.is_dir() && checked(&root, &version) {
            found = Some((version, root));
        }
    }
    found
}

/// Deletes every fetched copy but `keep`: those it replaces, and those of versions this build has
/// reached. What is not named for a version stays.
fn tidy(folder: &Path, keep: Option<&Version>) {
    let Ok(entries) = fs::read_dir(folder) else {
        return;
    };
    for entry in entries.flatten() {
        let named = entry
            .file_name()
            .to_str()
            .and_then(|name| Version::parse(name).ok());
        if named.is_some_and(|version| Some(&version) != keep) && entry.path().is_dir() {
            let _ = fs::remove_dir_all(entry.path());
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn version(text: &str) -> Version {
        Version::parse(text).unwrap()
    }

    fn fetched(folder: &Path, name: &str) {
        fs::create_dir_all(folder.join(name).join("app")).unwrap();
    }

    #[test]
    fn the_newest_fetched_copy_that_passes_its_checks_is_the_one_waiting() {
        let folder = tempfile::tempdir().unwrap();
        for name in ["1.2.0", "1.3.0", "1.4.0", "not-a-version"] {
            fetched(folder.path(), name);
        }
        fs::write(folder.path().join("update.log"), b"").unwrap();
        let current = version("1.2.0");
        let all = |_: &Path, _: &Version| true;
        let (found, root) = find_staged(folder.path(), &current, None, all).unwrap();
        assert_eq!(found, version("1.4.0"));
        assert!(root.ends_with("1.4.0/app"));
        // One that fails its checks is passed over for the next best.
        let not_1_4 = |_: &Path, version: &Version| *version != Version::new(1, 4, 0);
        assert_eq!(
            find_staged(folder.path(), &current, None, not_1_4)
                .unwrap()
                .0,
            version("1.3.0")
        );
        // Only the version asked for, and never one this build has reached.
        let only = version("1.3.0");
        assert_eq!(
            find_staged(folder.path(), &current, Some(&only), all)
                .unwrap()
                .0,
            only
        );
        assert!(find_staged(folder.path(), &version("1.4.0"), None, all).is_none());
    }

    #[test]
    fn a_folder_without_its_unpacked_copy_is_not_waiting() {
        let folder = tempfile::tempdir().unwrap();
        fs::create_dir_all(folder.path().join("2.0.0")).unwrap();
        assert!(
            find_staged(folder.path(), &version("1.0.0"), None, |_, _| true).is_none(),
            "a download that never finished left no copy"
        );
    }

    #[test]
    fn tidying_keeps_the_waiting_copy_and_what_is_not_a_version() {
        let folder = tempfile::tempdir().unwrap();
        for name in ["1.2.0", "1.3.0", "1.4.0"] {
            fetched(folder.path(), name);
        }
        fs::write(folder.path().join("update.log"), b"log").unwrap();
        fs::create_dir_all(folder.path().join("other")).unwrap();
        tidy(folder.path(), Some(&version("1.4.0")));
        assert!(folder.path().join("1.4.0/app").is_dir());
        assert!(!folder.path().join("1.3.0").exists());
        assert!(!folder.path().join("1.2.0").exists());
        assert!(folder.path().join("update.log").is_file());
        assert!(folder.path().join("other").is_dir());
        // With nothing waiting, every folder named for a version goes.
        tidy(folder.path(), None);
        assert!(!folder.path().join("1.4.0").exists());
        assert!(folder.path().join("update.log").is_file());
        assert!(folder.path().join("other").is_dir());
    }
}
