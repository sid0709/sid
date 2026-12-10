//! The blocker's saved choices, the lists on disk and the engine at work.

use super::*;

impl MobileShields {
    pub(super) fn saved(&self) -> MutexGuard<'_, Saved> {
        self.saved.lock().unwrap_or_else(|error| error.into_inner())
    }

    pub(super) fn keep(&self, saved: &Saved) {
        if let Err(error) = files::save_json(&self.folder.join("shields.json"), saved) {
            eprintln!("Sid: could not save the blocker's choices: {error}");
        }
    }

    pub(super) fn list_path(&self, id: &str) -> PathBuf {
        self.folder.join(format!("{id}.txt"))
    }

    pub(super) fn rules_dir(&self) -> PathBuf {
        self.folder.join("rules")
    }

    /// The text of the lists that are on disk, with the id of each.
    pub(super) fn texts(&self) -> Vec<(&'static str, String)> {
        LISTS
            .iter()
            .filter_map(|list| Some((list.id, fs::read_to_string(self.list_path(list.id)).ok()?)))
            .collect()
    }

    pub(super) fn engine(&self) -> Option<Arc<Engine>> {
        self.engine
            .read()
            .unwrap_or_else(|error| error.into_inner())
            .clone()
    }

    pub(super) fn install(&self, engine: Engine) {
        *self
            .engine
            .write()
            .unwrap_or_else(|error| error.into_inner()) = Some(Arc::new(engine));
    }
}

pub(super) fn now() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |duration| duration.as_secs())
}
