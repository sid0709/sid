//! Going back to the copy an earlier update kept. The helper that installs an update leaves the
//! copy it replaced beside the new one, as the install path with `.previous` added
//! (`SID.app.previous`), so that a person whose update misbehaves can return to it from
//! Settings > About. Only one is kept: the next update replaces it, and going back uses it up.
//! The Windows helper keeps one too (`helper::WINDOWS`), under the same name.

use std::{
    fs,
    path::{Path, PathBuf},
};

use semver::Version;

use super::{
    BUNDLE_ID, PACKAGE_MARKER, Swap, bundle_string, current_version, installed_copy, swap_on_exit,
    verify_root,
};

/// An earlier copy of Sid, kept beside the installed one.
pub(crate) struct Previous {
    version: Version,
    path: PathBuf,
    installed: PathBuf,
    executable: PathBuf,
}

impl Previous {
    pub(crate) fn version(&self) -> &Version {
        &self.version
    }
}

/// The copy the last update kept, when it is an older Sid than this one.
pub(crate) fn previous_copy() -> Option<Previous> {
    let (installed, executable) = installed_copy().ok()?;
    find(&installed, &executable, &current_version()?)
}

fn find(installed: &Path, executable: &Path, current: &Version) -> Option<Previous> {
    let path = kept_path(installed)?;
    let version = copy_version(&path)?;
    (version < *current && path.join(executable).is_file()).then(|| Previous {
        version,
        path,
        installed: installed.to_owned(),
        executable: executable.to_owned(),
    })
}

/// Where the helper keeps the copy it replaced: `$installed.previous` in its script.
fn kept_path(installed: &Path) -> Option<PathBuf> {
    let mut name = installed.file_name()?.to_os_string();
    name.push(".previous");
    Some(installed.with_file_name(name))
}

/// The version of a Sid copy, read the way an update's is, when it is one.
fn copy_version(copy: &Path) -> Option<Version> {
    let text = if cfg!(target_os = "macos") {
        if bundle_string(copy, "CFBundleIdentifier").as_deref() != Some(BUNDLE_ID) {
            return None;
        }
        bundle_string(copy, "CFBundleShortVersionString")?
    } else {
        let marker = fs::read_to_string(copy.join(PACKAGE_MARKER)).ok()?;
        marker.lines().next()?.trim().to_owned()
    };
    Version::parse(&text).ok()
}

/// Checks the kept copy as an update is checked, then starts a helper that puts it in place of
/// this one once Sid has quit. The caller quits Sid after this returns `Ok`.
pub(crate) fn roll_back_on_exit(previous: &Previous) -> Result<(), String> {
    verify_root(&previous.path, &previous.version, &previous.executable)
        .map_err(|_| "The earlier copy of Sid is damaged, so Sid did not go back to it.")?;
    swap_on_exit(
        &previous.installed,
        &previous.path,
        &previous.executable,
        Swap::GoBack,
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    const PLIST: &str = r#"<?xml version="1.0" encoding="UTF-8"?>
<!DOCTYPE plist PUBLIC "-//Apple//DTD PLIST 1.0//EN" "http://www.apple.com/DTDs/PropertyList-1.0.dtd">
<plist version="1.0"><dict>
<key>CFBundleIdentifier</key><string>IDENTIFIER</string>
<key>CFBundleShortVersionString</key><string>VERSION</string>
</dict></plist>"#;

    fn version(text: &str) -> Version {
        Version::parse(text).unwrap()
    }

    /// An installed copy in a temporary folder, and the executable's path inside it.
    fn installed(folder: &Path) -> (PathBuf, PathBuf) {
        let name = if cfg!(target_os = "macos") {
            "SID.app"
        } else {
            "SID-linux"
        };
        let executable = if cfg!(target_os = "macos") {
            PathBuf::from("Contents/MacOS/SID")
        } else {
            PathBuf::from("sid")
        };
        (folder.join(name), executable)
    }

    /// Lays out `copy` as a Sid copy of `version` that has `identifier`.
    fn lay_out(copy: &Path, executable: &Path, identifier: &str, version: &str) {
        fs::create_dir_all(copy.join(executable).parent().unwrap()).unwrap();
        fs::write(copy.join(executable), b"binary").unwrap();
        if cfg!(target_os = "macos") {
            fs::write(
                copy.join("Contents/Info.plist"),
                PLIST
                    .replace("IDENTIFIER", identifier)
                    .replace("VERSION", version),
            )
            .unwrap();
        } else {
            fs::write(copy.join(PACKAGE_MARKER), format!("{version}\n")).unwrap();
        }
    }

    #[test]
    fn the_kept_copy_sits_where_the_helper_puts_it() {
        assert_eq!(
            kept_path(Path::new("/Applications/SID.app")).unwrap(),
            Path::new("/Applications/SID.app.previous")
        );
        // The helper's script builds the same name: "$installed.previous".
        assert!(super::super::helper::POSIX_SWAP.contains(r#"previous="$installed.previous""#));
        // And so does the Windows one, in PowerShell's words.
        assert!(super::super::helper::WINDOWS.contains(r#"$previous = "${Installed}.previous""#));
    }

    #[test]
    fn the_copy_an_update_kept_is_found() {
        let folder = tempfile::tempdir().unwrap();
        let (installed, executable) = installed(folder.path());
        lay_out(&installed, &executable, BUNDLE_ID, "0.2.0");
        assert!(find(&installed, &executable, &version("0.2.0")).is_none());
        let kept = kept_path(&installed).unwrap();
        lay_out(&kept, &executable, BUNDLE_ID, "0.1.0");
        let found = find(&installed, &executable, &version("0.2.0")).expect("a kept copy");
        assert_eq!(found.version(), &version("0.1.0"));
        assert_eq!(found.path, kept);
    }

    #[test]
    fn only_an_older_version_counts_as_going_back() {
        let folder = tempfile::tempdir().unwrap();
        let (installed, executable) = installed(folder.path());
        lay_out(
            &kept_path(&installed).unwrap(),
            &executable,
            BUNDLE_ID,
            "0.2.0",
        );
        assert!(find(&installed, &executable, &version("0.2.0")).is_none());
        assert!(find(&installed, &executable, &version("0.1.0")).is_none());
        assert!(find(&installed, &executable, &version("0.2.1")).is_some());
    }

    #[test]
    fn something_that_is_not_a_sid_copy_is_not_offered() {
        let folder = tempfile::tempdir().unwrap();
        let (installed, executable) = installed(folder.path());
        let kept = kept_path(&installed).unwrap();
        let newer = version("9.0.0");
        // A folder with nothing in it.
        fs::create_dir_all(&kept).unwrap();
        assert!(find(&installed, &executable, &newer).is_none());
        // A Sid copy that has lost its executable.
        lay_out(&kept, &executable, BUNDLE_ID, "0.1.0");
        assert!(find(&installed, &executable, &newer).is_some());
        fs::remove_file(kept.join(&executable)).unwrap();
        assert!(find(&installed, &executable, &newer).is_none());
        // Another app's bundle: told apart by its identifier on macOS, where one is read. Elsewhere
        // the package marker is what makes a folder a Sid copy.
        lay_out(&kept, &executable, "com.example.other", "0.1.0");
        assert_eq!(
            find(&installed, &executable, &newer).is_some(),
            !cfg!(target_os = "macos")
        );
    }
}
