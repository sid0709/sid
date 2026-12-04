//! The folder the vault's files are kept in, `vault-files`, and what the vault does there. A path
//! from an entry is always checked before it is turned into a place on disk.

use std::{
    fs, io,
    path::{Path, PathBuf},
};

use crate::names::is_valid_path;

/// The folder, beside `vault.json`, in which the files of the vault are kept under their paths.
pub const FILES_FOLDER: &str = "vault-files";

#[derive(Clone, Debug)]
pub struct Disk {
    pub root: PathBuf,
}

impl Disk {
    /// The files of the vault kept in `directory`.
    pub fn of(directory: &Path) -> Self {
        Self {
            root: directory.join(FILES_FOLDER),
        }
    }

    /// Where a file of the vault is: built from the path as text, so a name with a `#`, a `+` or a
    /// `%` in it is a name.
    pub fn path(&self, path: &str) -> PathBuf {
        path.split('/')
            .fold(self.root.clone(), |at, part| at.join(part))
    }

    pub fn exists(&self, path: &str) -> bool {
        is_valid_path(path) && self.path(path).exists()
    }

    /// Deletes a file's copy and the folders it leaves empty (a folder holding only a `.DS_Store`
    /// is empty), never the root.
    pub fn remove(&self, path: &str) {
        if !is_valid_path(path) {
            return;
        }
        let file = self.path(path);
        let _ = remove_any(&file);
        let mut folder = file.parent();
        while let Some(at) = folder.filter(|at| at.starts_with(&self.root) && *at != self.root) {
            let held = fs::read_dir(at)
                .map(|entries| {
                    entries
                        .filter_map(Result::ok)
                        .any(|entry| entry.file_name() != ".DS_Store")
                })
                .unwrap_or(false);
            if held {
                break;
            }
            let _ = fs::remove_dir_all(at);
            folder = at.parent();
        }
    }

    /// Copies `source` to `path`, in place of whatever a failed attempt left there.
    pub fn copy(&self, source: &Path, path: &str) -> io::Result<()> {
        if !is_valid_path(path) {
            return Err(io::Error::new(
                io::ErrorKind::InvalidInput,
                "the name is not one the vault can keep",
            ));
        }
        let target = self.path(path);
        if let Some(parent) = target.parent() {
            fs::create_dir_all(parent)?;
        }
        if target.exists() {
            remove_any(&target)?;
        }
        fs::copy(source, &target)?;
        Ok(())
    }
}

fn remove_any(path: &Path) -> io::Result<()> {
    if fs::symlink_metadata(path)?.is_dir() {
        fs::remove_dir_all(path)
    } else {
        fs::remove_file(path)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn removing_a_file_takes_the_folders_it_leaves_empty() {
        let home = tempfile::tempdir().unwrap();
        let disk = Disk::of(home.path());
        let source = home.path().join("x.pdf");
        fs::write(&source, "x").unwrap();
        disk.copy(&source, "A/B/x.pdf").unwrap();
        disk.copy(&source, "A/y.pdf").unwrap();
        fs::write(disk.path("A/B/.DS_Store"), "").unwrap();
        disk.remove("A/B/x.pdf");
        assert!(!disk.exists("A/B") && disk.exists("A/y.pdf"));
        disk.remove("A/y.pdf");
        assert!(!disk.exists("A") && disk.root.exists() && source.exists());
        assert!(disk.copy(&source, "../out").is_err());
    }
}
