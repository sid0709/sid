use std::{io, path::Path};

use serde::{Deserialize, Serialize};

use super::{Session, load_json, save_json};

/// Keep the first window in the original session format so existing profiles still restore.
#[derive(Serialize, Deserialize)]
struct Windows {
    #[serde(flatten)]
    first: Session,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    other_windows: Vec<Session>,
}

impl Session {
    pub fn load_windows(path: &Path) -> io::Result<Vec<Self>> {
        let Some(windows) = load_json::<Windows>(path)? else {
            return Ok(Vec::new());
        };
        Ok(std::iter::once(windows.first)
            .chain(windows.other_windows)
            .collect())
    }

    pub fn save_windows(path: &Path, mut sessions: impl Iterator<Item = Self>) -> io::Result<()> {
        let Some(first) = sessions.next() else {
            return Ok(());
        };
        save_json(
            &Windows {
                first,
                other_windows: sessions.collect(),
            },
            path,
        )
    }
}
