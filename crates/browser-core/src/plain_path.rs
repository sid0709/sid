//! The form of a folder's path that Chromium is given.

use std::path::PathBuf;

/// `path` without the `\\?\` that Windows puts before a path it has resolved
/// (`std::fs::canonicalize`): `\\?\C:\Sid` is `C:\Sid`, and `\\?\UNC\server\share` is
/// `\\server\share`. A path of any other kind stays as it is.
///
/// Windows takes what follows that prefix letter by letter: a `/` in it is no separator but a
/// character no file name may have. LevelDB, which Chromium keeps most of a profile's databases
/// in, names a file of a database `<folder>/LOCK`, so under a folder in that form none of them
/// opened: no extension had its `chrome.storage` and no site its IndexedDB.
pub fn plain_path(path: PathBuf) -> PathBuf {
    let Some(rest) = path.to_str().and_then(|text| text.strip_prefix(r"\\?\")) else {
        return path;
    };
    if let Some(share) = rest.strip_prefix(r"UNC\") {
        return PathBuf::from(format!(r"\\{share}"));
    }
    match rest.as_bytes() {
        [letter, b':', b'\\', ..] if letter.is_ascii_alphabetic() => PathBuf::from(rest),
        // A volume or a device by its own name has no other form.
        _ => path,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_resolved_windows_path_loses_its_prefix_and_nothing_else() {
        for (resolved, plain) in [
            (
                r"\\?\C:\Users\me\AppData\Local\Sid\chromium",
                r"C:\Users\me\AppData\Local\Sid\chromium",
            ),
            (r"\\?\d:\", r"d:\"),
            (r"\\?\UNC\server\share\Sid", r"\\server\share\Sid"),
        ] {
            assert_eq!(plain_path(resolved.into()), PathBuf::from(plain));
        }
        for path in [
            r"C:\Users\me\AppData\Local\Sid",
            r"\\server\share\Sid",
            r"\\?\Volume{26a21bda-a627-11d7-9931-806e6f6e6963}\Sid",
            r"\\.\pipe\sid",
            "/Users/me/Library/Application Support/SID",
            "",
        ] {
            assert_eq!(plain_path(path.into()), PathBuf::from(path));
        }
    }

    /// The fault this is for, with a file named as LevelDB names it.
    #[cfg(windows)]
    #[test]
    fn a_database_opens_under_the_plain_form_of_a_resolved_folder_only() {
        let folder = tempfile::tempdir().unwrap();
        let resolved = folder.path().canonicalize().unwrap();
        let lock = |folder: &std::path::Path| {
            std::fs::File::create(format!("{}/LOCK", folder.display())).map(drop)
        };
        assert!(resolved.to_str().unwrap().starts_with(r"\\?\"));
        assert!(lock(&resolved).is_err());
        lock(&plain_path(resolved)).unwrap();
        assert!(folder.path().join("LOCK").is_file());
    }
}
