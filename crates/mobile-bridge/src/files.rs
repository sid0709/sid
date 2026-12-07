//! Small files the mobile apps keep (settings, the download list, the blocker's state): each is
//! written whole or not at all, so a crash cannot leave half a file.

use std::{
    fs, io,
    io::Write as _,
    path::{Path, PathBuf},
};

use serde::{Serialize, de::DeserializeOwned};

/// Replaces the file at `path` with `bytes` in one step.
pub(crate) fn write_atomic(path: &Path, bytes: &[u8]) -> io::Result<()> {
    let parent = path
        .parent()
        .filter(|parent| !parent.as_os_str().is_empty())
        .unwrap_or(Path::new("."));
    fs::create_dir_all(parent)?;
    let mut file = tempfile::NamedTempFile::new_in(parent)?;
    file.write_all(bytes)?;
    file.as_file().sync_all()?;
    file.persist(path)?;
    Ok(())
}

pub(crate) fn save_json<T: Serialize>(path: &Path, value: &T) -> io::Result<()> {
    write_atomic(path, &serde_json::to_vec(value).map_err(io::Error::other)?)
}

/// The value a JSON file holds. A file that is not there, or that cannot be read, gives the
/// default: these files hold choices and lists that the apps can start without.
pub(crate) fn load_json<T: DeserializeOwned + Default>(path: &Path) -> T {
    fs::read(path)
        .ok()
        .and_then(|bytes| serde_json::from_slice(&bytes).ok())
        .unwrap_or_default()
}

/// A file of the same folder as `path`, under another name.
pub(crate) fn sibling(path: &Path, name: &str) -> PathBuf {
    path.with_file_name(name)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_file_is_replaced_whole_and_a_missing_one_reads_as_the_default() {
        let folder = tempfile::tempdir().unwrap();
        let path = folder.path().join("deeper").join("choices.json");
        assert_eq!(load_json::<Vec<u8>>(&path), Vec::<u8>::new());
        save_json(&path, &vec![1_u8, 2, 3]).unwrap();
        assert_eq!(load_json::<Vec<u8>>(&path), [1, 2, 3]);
        save_json(&path, &vec![4_u8]).unwrap();
        assert_eq!(load_json::<Vec<u8>>(&path), [4]);
        fs::write(&path, "{ not json").unwrap();
        assert_eq!(load_json::<Vec<u8>>(&path), Vec::<u8>::new());
        assert_eq!(
            sibling(&path, "other.json"),
            folder.path().join("deeper").join("other.json")
        );
    }
}
