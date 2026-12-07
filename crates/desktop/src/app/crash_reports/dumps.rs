use std::{
    fs::{self, File},
    io::{self, Read as _},
    path::{Path, PathBuf},
    time::UNIX_EPOCH,
};

use serde::{Deserialize, Serialize};

const MAX_DUMP_BYTES: u64 = 20 * 1024 * 1024;

#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
pub(super) struct Dump {
    bucket: usize,
    leaf: String,
    pub(super) time: u64,
    pub(super) size: u64,
}

impl Dump {
    pub(super) fn id(&self) -> String {
        format!("{}:{}:{}", self.bucket, self.time, self.leaf)
    }

    fn path(&self, buckets: &[PathBuf]) -> Option<PathBuf> {
        let directory = buckets.get(self.bucket)?;
        if !valid_leaf(&self.leaf) || !fs::symlink_metadata(directory).ok()?.is_dir() {
            return None;
        }
        Some(directory.join(&self.leaf))
    }

    pub(super) fn read(&self, buckets: &[PathBuf]) -> io::Result<Vec<u8>> {
        let path = self
            .path(buckets)
            .filter(|path| read_dump(self.bucket, path).as_ref() == Some(self))
            .ok_or(io::ErrorKind::NotFound)?;
        let mut contents = Vec::new();
        File::open(path)?
            .take(MAX_DUMP_BYTES + 1)
            .read_to_end(&mut contents)?;
        if contents.len() as u64 != self.size || !contents.starts_with(b"MDMP") {
            return Err(io::ErrorKind::InvalidData.into());
        }
        Ok(contents)
    }

    pub(super) fn delete(&self, buckets: &[PathBuf]) -> io::Result<()> {
        let Some(path) = self.path(buckets) else {
            return Ok(());
        };
        if read_dump(self.bucket, &path).as_ref() != Some(self) {
            return Ok(());
        }
        match fs::remove_file(&path) {
            Err(error) if error.kind() == io::ErrorKind::NotFound => {}
            result => result?,
        }
        let _ = fs::remove_file(path.with_extension("meta"));
        Ok(())
    }
}

pub(super) fn discover(buckets: &[PathBuf]) -> Vec<Dump> {
    let mut reports: Vec<_> = buckets
        .iter()
        .enumerate()
        .filter(|(_, path)| fs::symlink_metadata(path).is_ok_and(|meta| meta.is_dir()))
        .flat_map(|(bucket, path)| {
            fs::read_dir(path)
                .into_iter()
                .flatten()
                .filter_map(move |entry| read_dump(bucket, &entry.ok()?.path()))
        })
        .collect();
    reports.sort_unstable_by_key(|report| std::cmp::Reverse(report.time));
    reports
}

fn read_dump(bucket: usize, path: &Path) -> Option<Dump> {
    let leaf = path.file_name()?.to_str()?;
    if !valid_leaf(leaf) {
        return None;
    }
    let metadata = fs::symlink_metadata(path).ok()?;
    if !metadata.is_file() || !(32..=MAX_DUMP_BYTES).contains(&metadata.len()) {
        return None;
    }
    let time = metadata.modified().ok()?.duration_since(UNIX_EPOCH).ok()?;
    Some(Dump {
        bucket,
        leaf: leaf.to_owned(),
        time: u64::try_from(time.as_millis()).ok()?,
        size: metadata.len(),
    })
}

fn valid_leaf(leaf: &str) -> bool {
    leaf.strip_suffix(".dmp").is_some_and(|name| {
        !name.is_empty()
            && name.len() <= 80
            && name
                .bytes()
                .all(|byte| byte.is_ascii_alphanumeric() || byte == b'-')
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_known_regular_minidumps_can_be_read_and_deleted() {
        let root = tempfile::tempdir().unwrap();
        let buckets = [root.path().to_owned()];
        let valid = root.path().join("5d9140a7-e32e-4134-b25a-f37a84bfec41.dmp");
        let mut minidump = [0; 64];
        minidump[..4].copy_from_slice(b"MDMP");
        fs::write(&valid, minidump).unwrap();
        fs::write(root.path().join("browser.log"), minidump).unwrap();
        fs::write(root.path().join("tiny.dmp"), b"MDMP").unwrap();
        #[cfg(unix)]
        std::os::unix::fs::symlink(&valid, root.path().join("link.dmp")).unwrap();

        let reports = discover(&buckets);
        assert_eq!(reports.len(), 1);
        assert_eq!(reports[0].read(&buckets).unwrap(), minidump);
        let mut forged = reports[0].clone();
        forged.leaf = "../outside.dmp".into();
        assert!(forged.read(&buckets).is_err());
        reports[0].delete(&buckets).unwrap();
        assert!(!valid.exists());
    }
}
