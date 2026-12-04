use std::{
    cell::{Cell, RefCell},
    collections::{BTreeMap, BTreeSet},
    path::{Path, PathBuf},
    rc::Rc,
};

use browser_core::{Profile, Session};

use crate::window::ProfileWriter;

pub(super) struct ProfileStore {
    profile: RefCell<Profile>,
    writer: ProfileWriter,
    session: PathBuf,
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
        Self {
            profile: RefCell::new(profile),
            writer: ProfileWriter::new(session.with_file_name("browser.json")),
            session,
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

    pub(super) fn profile(&self) -> Profile {
        self.profile.borrow().clone()
    }

    pub(super) fn commit(&self, previous: &Profile, edited: &Profile) {
        let mut profile = self.profile.borrow_mut();
        if profile.apply_changes(previous, edited) {
            self.revision.set(self.revision.get() + 1);
            self.writer.save(&profile);
        }
    }

    pub(super) fn attach(self: &Rc<Self>, restorable: bool) -> ProfileWindow {
        let id = restorable.then(|| {
            let id = self.next_window.get();
            self.next_window.set(id + 1);
            self.live.borrow_mut().insert(id);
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

    /// Records the window's session as it is now, so that the windows survive a crash.
    pub(crate) fn checkpoint(&self, session: Session) {
        let Some(id) = self.id else { return };
        let mut checkpoints = self.store.checkpoints.borrow_mut();
        checkpoints.insert(id, session);
        if let Err(error) = Session::save_windows(&self.store.session, checkpoints.values().cloned())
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
    }
}

impl Drop for ProfileWindow {
    fn drop(&mut self) {
        if let Some(id) = self.id {
            self.store.live.borrow_mut().remove(&id);
        }
    }
}
