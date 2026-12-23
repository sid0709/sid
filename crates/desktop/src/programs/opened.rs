//! What a program left in a folder, opened: it may have locked a file, or closed a folder to
//! everybody, and then neither could be read, moved or removed. And no file it left can be started: a
//! person who opens one from the chat gets to see it, and starts nothing.

use std::{
    ffi::CString,
    fs::{self, Metadata, Permissions},
    os::{
        macos::fs::MetadataExt as _,
        unix::{ffi::OsStrExt, fs::PermissionsExt},
    },
    path::Path,
};

/// Opens all that is in the folder, and the folder itself. What cannot be opened stays as it is: it
/// is told by whoever tries to read it.
pub(super) fn open(place: &Path) {
    let Ok(about) = fs::symlink_metadata(place) else {
        return;
    };
    // The rights of a link are those of what it leads to, which is not ours.
    if about.is_symlink() {
        return;
    }
    unlock(place, &about);
    let mode = about.permissions().mode() & 0o7777;
    let wanted = if about.is_dir() {
        mode & 0o777 | 0o700
    } else {
        mode & 0o666 | 0o600
    };
    if mode != wanted {
        let _ = fs::set_permissions(place, Permissions::from_mode(wanted));
    }
    if about.is_dir() {
        for entry in fs::read_dir(place).into_iter().flatten().flatten() {
            open(&entry.path());
        }
    }
}

/// Takes the locks away that keep a file from being changed or removed, as Finder's "Locked" does.
fn unlock(place: &Path, about: &Metadata) {
    if about.st_flags() & (libc::UF_IMMUTABLE | libc::UF_APPEND) == 0 {
        return;
    }
    if let Ok(path) = CString::new(place.as_os_str().as_bytes()) {
        // SAFETY: `path` is a string that ends with a zero and lives through the call.
        unsafe { libc::lchflags(path.as_ptr(), 0) };
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn lock(place: &Path, flags: u32) {
        let path = CString::new(place.as_os_str().as_bytes()).unwrap();
        // SAFETY: as in `unlock`.
        assert_eq!(unsafe { libc::lchflags(path.as_ptr(), flags) }, 0);
    }

    #[test]
    fn locked_files_and_closed_folders_can_be_read_and_removed_again() {
        let folder = tempfile::tempdir().unwrap();
        let root = folder.path().join("left");
        fs::create_dir_all(root.join("closed/within")).unwrap();
        for (name, flags) in [
            ("locked.txt", libc::UF_IMMUTABLE),
            ("closed/within/added.txt", libc::UF_APPEND),
        ] {
            fs::write(root.join(name), "kept").unwrap();
            lock(&root.join(name), flags);
        }
        lock(&root.join("closed/within"), libc::UF_IMMUTABLE);
        fs::set_permissions(root.join("closed"), Permissions::from_mode(0)).unwrap();
        fs::set_permissions(&root, Permissions::from_mode(0o500)).unwrap();
        assert!(fs::remove_dir_all(&root).is_err(), "it cannot be removed");
        open(&root);
        let read = fs::read_to_string(root.join("closed/within/added.txt"));
        assert_eq!(read.unwrap(), "kept");
        fs::remove_dir_all(&root).unwrap();
        open(&root);
    }

    /// What is no lock stays: a file that is hidden is hidden.
    #[test]
    fn a_file_without_a_lock_keeps_its_marks() {
        let folder = tempfile::tempdir().unwrap();
        let file = folder.path().join("hidden.txt");
        fs::write(&file, "").unwrap();
        lock(&file, libc::UF_HIDDEN);
        open(folder.path());
        assert_eq!(fs::metadata(&file).unwrap().st_flags(), libc::UF_HIDDEN);
    }

    #[test]
    fn no_file_that_was_left_can_be_started_and_nothing_behind_a_link_is_touched() {
        let folder = tempfile::tempdir().unwrap();
        let (root, outside) = (folder.path().join("left"), folder.path().join("tool"));
        fs::create_dir(&root).unwrap();
        for file in [root.join("run.command"), outside.clone()] {
            fs::write(&file, "#!/bin/sh\n").unwrap();
            fs::set_permissions(file, Permissions::from_mode(0o4755)).unwrap();
        }
        std::os::unix::fs::symlink(&outside, root.join("link")).unwrap();
        fs::write(root.join("plain.txt"), "").unwrap();
        fs::set_permissions(root.join("plain.txt"), Permissions::from_mode(0o644)).unwrap();
        let mode = |path: &Path| fs::metadata(path).unwrap().permissions().mode() & 0o7777;
        open(&root);
        assert_eq!(mode(&root.join("run.command")), 0o644);
        assert_eq!(mode(&root.join("plain.txt")), 0o644);
        assert_eq!(mode(&outside) & 0o777, 0o755, "what a link leads to");
    }
}
