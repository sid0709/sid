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

    pub(super) fn attach(self: &Rc<Self>) -> ProfileWindow {
        let id = self.next_window.get();
        self.next_window.set(id + 1);
        self.live.borrow_mut().insert(id);
        ProfileWindow {
            store: self.clone(),
            id,
        }
    }
}

pub(crate) struct ProfileWindow {
    store: Rc<ProfileStore>,
    id: u64,
}

impl ProfileWindow {
    pub(crate) fn path(&self) -> &Path {
        &self.store.session
    }

    pub(crate) fn snapshot(&self) -> (u64, Profile) {
        (self.store.revision.get(), self.store.profile())
    }

    pub(crate) fn revision(&self) -> u64 {
        self.store.revision.get()
    }

    pub(crate) fn commit(&self, previous: &Profile, edited: &Profile) {
        self.store.commit(previous, edited);
    }

    pub(crate) fn close(&self, session: Session, quitting: bool) {
        let mut live = self.store.live.borrow_mut();
        live.remove(&self.id);
        let mut windows = self.store.quitting.borrow_mut();
        if quitting || live.is_empty() {
            windows.insert(self.id, session);
        }
        if live.is_empty()
            && let Err(error) = Session::save_windows(
                &self.store.session,
                std::mem::take(&mut *windows).into_values(),
            )
        {
            eprintln!("SID: could not save session: {error}");
        }
    }
}

impl Drop for ProfileWindow {
    fn drop(&mut self) {
        self.store.live.borrow_mut().remove(&self.id);
    }
}
