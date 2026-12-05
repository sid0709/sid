mod windows;

use std::{fs, io, path::Path};

#[derive(Clone, Default, serde::Serialize, serde::Deserialize)]
#[serde(default)]
pub struct Session {
    pub addresses: Vec<String>,
    pub active: usize,
    pub details: Vec<TabDetails>,
    pub workspace: usize,
    pub selections: Vec<(usize, usize)>,
    pub collapsed_groups: Vec<(usize, String)>,
    pub splits: Vec<(usize, usize)>,
    pub window_name: String,
}

#[derive(Clone, Default, serde::Serialize, serde::Deserialize)]
#[serde(default)]
pub struct TabDetails {
    pub title: String,
    pub workspace: usize,
    pub pinned: bool,
    pub muted: bool,
    pub group: Option<String>,
    pub group_color: crate::GroupColor,
    pub last_viewed_day: Option<i32>,
    pub container: Option<String>,
}

impl Session {
    pub fn load(path: &Path) -> io::Result<Self> {
        Ok(load_json(path)?.unwrap_or_default())
    }

    pub fn save(&self, path: &Path) -> io::Result<()> {
        save_json(self, path)
    }
}

pub(crate) fn load_json<T: serde::de::DeserializeOwned>(path: &Path) -> io::Result<Option<T>> {
    match fs::File::open(path) {
        Ok(file) => serde_json::from_reader(io::BufReader::new(file)).map_err(Into::into),
        Err(error) if error.kind() == io::ErrorKind::NotFound => Ok(None),
        Err(error) => Err(error),
    }
}

pub(crate) fn save_json<T: serde::Serialize>(value: &T, path: &Path) -> io::Result<()> {
    save_bytes(&serde_json::to_vec(value)?, path)
}

/// Replaces the file at `path` with `bytes` in one step, so that it is never half written.
pub(crate) fn save_bytes(bytes: &[u8], path: &Path) -> io::Result<()> {
    let parent = path
        .parent()
        .filter(|path| !path.as_os_str().is_empty())
        .unwrap_or(Path::new("."));
    fs::create_dir_all(parent)?;
    let mut file = tempfile::NamedTempFile::new_in(parent)?;
    io::Write::write_all(file.as_file_mut(), bytes)?;
    file.as_file().sync_all()?;
    file.persist(path)?;
    Ok(())
}
