use std::{
    cell::{Cell, RefCell},
    collections::{BTreeMap, BTreeSet},
    io,
    path::{Path, PathBuf},
    rc::Rc,
};

use browser_core::{ClosedRecord, Profile, Session};

use crate::history_index::HistoryIndex;
use crate::icons::KeptIcons;
use crate::window::ProfileWriter;

/// The marker left beside the session file while windows are open. It is gone after a clean
/// close, so finding it at the next launch means the last run ended without closing them.
const RUNNING_FILE: &str = "running";

pub(super) struct ProfileStore {
    profile: RefCell<Profile>,
    writer: ProfileWriter,
    history_index: HistoryIndex,
    /// The icons of the bookmarked sites.
    icons: KeptIcons,
    session: PathBuf,
    running: PathBuf,
    crashed: bool,
    revision: Cell<u64>,
    next_window: Cell<u64>,
    live: RefCell<BTreeSet<u64>>,
    quitting: RefCell<BTreeMap<u64, Session>>,
    /// The latest session of each open window, written as they change so that a crash loses
    /// little.
    checkpoints: RefCell<BTreeMap<u64, Session>>,
}

impl ProfileStore {
    pub(super) fn new(profile: Profile, session: PathBuf) -> Self {
        let running = session.with_file_name(RUNNING_FILE);
        let crashed = running.exists();
        Self {
            profile: RefCell::new(profile),
            writer: ProfileWriter::new(session.with_file_name("browser.json")),
            history_index: HistoryIndex::new(session.parent().unwrap_or(Path::new("."))),
            icons: KeptIcons::new(session.parent().unwrap_or(Path::new("."))),
            session,
            running,
            crashed,
            revision: Cell::new(0),
            next_window: Cell::new(0),
            live: RefCell::default(),
            quitting: RefCell::default(),
            checkpoints: RefCell::default(),
        }
    }

    pub(super) fn session_path(&self) -> &Path {
        &self.session
    }

    pub(super) fn stop_history_capture(&self) {
        self.history_index.cancel_pending();
    }

    /// Whether the last run ended while windows of this profile were open.
    pub(super) fn crashed(&self) -> bool {
        self.crashed
    }

    pub(super) fn closed_records(&self) -> Vec<ClosedRecord> {
        self.profile.borrow().recently_closed.clone()
    }

    pub(super) fn set_closed_records(&self, records: Vec<ClosedRecord>) {
        let mut profile = self.profile.borrow_mut();
        if profile.recently_closed != records {
            profile.recently_closed = records;
            self.writer.save(&profile);
        }
    }

    fn mark_running(&self) {
        if let Err(error) = std::fs::write(&self.running, std::process::id().to_string()) {
            eprintln!("SID: could not mark the session as running: {error}");
        }
    }

    fn clear_running(&self) {
        if let Err(error) = std::fs::remove_file(&self.running)
            && error.kind() != std::io::ErrorKind::NotFound
        {
            eprintln!("SID: could not clear the running marker: {error}");
        }
    }

    pub(super) fn profile(&self) -> Profile {
        self.profile.borrow().clone()
    }

    pub(super) fn commit(&self, previous: &Profile, edited: &Profile) {
        let mut profile = self.profile.borrow_mut();
        let old_history = profile.preferences.history_text.clone();
        if profile.apply_changes(previous, edited) {
            if profile.preferences.history_text != old_history {
                self.history_index.cancel_pending();
            }
            self.revision.set(self.revision.get() + 1);
            self.writer.save(&profile);
        }
    }

    /// Saves first-run choices before setup is marked complete, even when defaults were kept.
    pub(super) fn finish_setup(&self, profile: Profile) -> io::Result<()> {
        self.writer.save_now(profile.clone())?;
        self.profile.replace(profile);
        self.revision.set(self.revision.get() + 1);
        Ok(())
    }

    /// A web app's window: it has the profile, but it is none of the windows the profile
    /// restores, so it is not counted among them and keeps no session.
    pub(super) fn attach_app(self: &Rc<Self>) -> ProfileWindow {
        let id = self.next_window.get();
        self.next_window.set(id + 1);
        ProfileWindow {
            store: self.clone(),
            id: Some(id),
        }
    }

    pub(super) fn attach(self: &Rc<Self>, restorable: bool) -> ProfileWindow {
        let id = restorable.then(|| {
            let id = self.next_window.get();
            self.next_window.set(id + 1);
            self.live.borrow_mut().insert(id);
            self.mark_running();
            id
        });
        ProfileWindow {
            store: self.clone(),
            id,
        }
    }
}

pub(crate) struct ProfileWindow {
    store: Rc<ProfileStore>,
    id: Option<u64>,
}

impl ProfileWindow {
    pub(crate) fn icons(&self) -> &KeptIcons {
        &self.store.icons
    }

    pub(crate) fn history_index(&self) -> Option<HistoryIndex> {
        self.id.map(|_| self.store.history_index.clone())
    }

    pub(crate) fn path(&self) -> Option<&Path> {
        self.id.map(|_| self.store.session.as_path())
    }

    pub(crate) fn snapshot(&self) -> (u64, Profile) {
        let profile = self.store.profile.borrow();
        let profile = if self.id.is_some() {
            profile.clone()
        } else {
            profile.incognito()
        };
        (self.revision(), profile)
    }

    pub(crate) fn revision(&self) -> u64 {
        self.store.revision.get()
    }

    pub(crate) fn commit(&self, previous: &Profile, edited: &Profile) {
        if self.id.is_some() {
            self.store.commit(previous, edited);
        }
    }

    /// The recently closed list the profile keeps. A private window keeps none.
    pub(crate) fn closed_records(&self) -> Vec<ClosedRecord> {
        if self.id.is_some() {
            self.store.closed_records()
        } else {
            Vec::new()
        }
    }

    pub(crate) fn set_closed_records(&self, records: Vec<ClosedRecord>) {
        if self.id.is_some() {
            self.store.set_closed_records(records);
        }
    }

    /// Records the window's session as it is now, so that the windows survive a crash.
    pub(crate) fn checkpoint(&self, session: Session) {
        let Some(id) = self.id else { return };
        let mut checkpoints = self.store.checkpoints.borrow_mut();
        checkpoints.insert(id, session);
        if let Err(error) =
            Session::save_windows(&self.store.session, checkpoints.values().cloned())
        {
            eprintln!("SID: could not save session: {error}");
        }
    }

    pub(crate) fn close(&self, session: Session, quitting: bool) {
        let Some(id) = self.id else { return };
        let mut live = self.store.live.borrow_mut();
        live.remove(&id);
        let mut checkpoints = self.store.checkpoints.borrow_mut();
        checkpoints.remove(&id);
        let mut windows = self.store.quitting.borrow_mut();
        if quitting || live.is_empty() {
            windows.insert(id, session);
        }
        let result = if live.is_empty() {
            Session::save_windows(
                &self.store.session,
                std::mem::take(&mut *windows).into_values(),
            )
        } else if quitting {
            Ok(())
        } else {
            Session::save_windows(&self.store.session, checkpoints.values().cloned())
        };
        if let Err(error) = result {
            eprintln!("SID: could not save session: {error}");
        }
        if live.is_empty() {
            self.store.clear_running();
        }
    }
}

impl Drop for ProfileWindow {
    fn drop(&mut self) {
        if let Some(id) = self.id {
            let mut live = self.store.live.borrow_mut();
            live.remove(&id);
            if live.is_empty() {
                self.store.clear_running();
            }
        }
    }
}
