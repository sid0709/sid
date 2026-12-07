//! Downloaded lists and the engine built from them.

use super::*;

#[uniffi::export]
impl MobileShields {
    /// The lists to download now: all of them when a day has passed since the last check or
    /// one is missing on disk, else none.
    pub fn lists_to_fetch(&self) -> Vec<MobileListRequest> {
        let saved = self.saved();
        let stale = saved
            .updated
            .is_none_or(|at| now().saturating_sub(at) > UPDATE_EVERY);
        let missing = LISTS.iter().any(|list| !self.list_path(list.id).exists());
        if !stale && !missing {
            return Vec::new();
        }
        LISTS
            .iter()
            .map(|list| MobileListRequest {
                id: list.id.to_owned(),
                url: list.url.to_owned(),
                // A list that is not on disk is fetched whole.
                etag: self
                    .list_path(list.id)
                    .exists()
                    .then(|| saved.etags.get(list.id).cloned())
                    .flatten(),
            })
            .collect()
    }

    /// Keeps a downloaded list. False when it is not one of the lists, or too short or too long
    /// to be one.
    pub fn store_list(&self, id: String, text: String, etag: Option<String>) -> bool {
        if !LISTS.iter().any(|list| list.id == id)
            || text.len() < SHORTEST_LIST
            || text.len() > LONGEST_LIST
        {
            return false;
        }
        if let Err(error) = files::write_atomic(&self.list_path(&id), text.as_bytes()) {
            eprintln!("Sid: could not keep a filter list: {error}");
            return false;
        }
        let mut saved = self.saved();
        match etag {
            Some(etag) => {
                saved.etags.insert(id, etag);
            }
            None => {
                saved.etags.remove(&id);
            }
        }
        self.keep(&saved);
        true
    }

    /// Notes that the lists were checked just now, whether or not one was new.
    pub fn lists_checked(&self) {
        let mut saved = self.saved();
        saved.updated = Some(now());
        self.keep(&saved);
    }

    /// When the lists were last checked, in seconds since 1970.
    pub fn last_checked(&self) -> Option<u64> {
        self.saved().updated
    }

    /// Whether any list is on disk.
    pub fn has_lists(&self) -> bool {
        LISTS.iter().any(|list| self.list_path(list.id).exists())
    }

    /// Builds the engine from the lists on disk, puts it to work and keeps it for the next start.
    /// Takes a while: never on the main thread. False when no list is there yet.
    pub fn rebuild_engine(&self) -> bool {
        let texts = self.texts();
        if texts.is_empty() {
            return false;
        }
        let mut set = FilterSet::new(false);
        for (_, text) in texts {
            set.add_filter_list(text, ParseOptions::default());
        }
        let engine = Engine::new_with_filter_set(set);
        if let Err(error) =
            files::write_atomic(&self.folder.join("engine.dat"), &engine.serialize())
        {
            eprintln!("Sid: could not keep the blocker: {error}");
        }
        self.install(engine);
        true
    }

    /// Puts the engine kept on disk to work, or builds one from the lists. False when there is
    /// neither.
    pub fn load_engine(&self) -> bool {
        if let Ok(bytes) = fs::read(self.folder.join("engine.dat")) {
            let mut engine = Engine::default();
            if engine.deserialize(&bytes).is_ok() {
                self.install(engine);
                return true;
            }
        }
        self.rebuild_engine()
    }
}
