//! What a section of Settings does when it is opened. The window tells these when a tab goes to a
//! section it draws (`window/native_settings.rs`), as its page did when it was asked for.

use super::{Operation, Pages};

impl Pages {
    /// The Diary is opened: today's summary is due (`take_diary_opened`).
    pub(crate) fn open_diary(&self) {
        self.lock().diary_opened = true;
    }

    /// Connected Apps is opened: the sign-ins are to be checked (`take_connect_opened`).
    pub(crate) fn open_connected_apps(&self) {
        self.lock().connect_opened = true;
    }

    /// A section that shows what Sid keeps private (the passwords, the cards and addresses, the
    /// sign-ins of apps) is opened: that is read from its file, the first time in a window and not
    /// in a guest's.
    pub(crate) fn want_private_data(&self) {
        let mut state = self.lock();
        if state.snapshot.guest || state.private_requested {
            return;
        }
        state.private_requested = true;
        state.pending = true;
        state
            .operations
            .push(Operation::Private(crate::private_data::Change::Refresh));
    }
}

#[cfg(test)]
mod tests {
    use browser_core::{AgentSettings, Profile};

    use super::*;
    use crate::agent_settings::AgentHub;

    fn window_pages(guest: bool) -> (tempfile::TempDir, Pages) {
        let folder = tempfile::tempdir().unwrap();
        let hub = AgentHub::start(folder.path(), AgentSettings::default()).unwrap();
        let pages = Pages::stand(hub, &Profile::default(), guest, false, true);
        (folder, pages)
    }

    #[test]
    fn what_sid_keeps_private_is_read_once_and_not_in_a_guests_window() {
        let (_folder, pages) = window_pages(false);
        assert!(pages.take_update().is_none());
        pages.want_private_data();
        let update = pages.take_update().expect("a change to take");
        assert!(matches!(
            update.operations.as_slice(),
            [Operation::Private(crate::private_data::Change::Refresh)]
        ));
        // Opened again, it is not read again.
        pages.want_private_data();
        assert!(pages.take_update().is_none());

        let (_folder, guest) = window_pages(true);
        guest.want_private_data();
        assert!(guest.take_update().is_none());
    }

    #[test]
    fn the_diary_and_connected_apps_are_told_once_each_time_they_are_opened() {
        let (_folder, pages) = window_pages(false);
        assert!(!pages.take_diary_opened() && !pages.take_connect_opened());
        pages.open_diary();
        assert!(pages.take_diary_opened());
        assert!(!pages.take_diary_opened(), "told once");
        assert!(!pages.take_connect_opened(), "the other is not");
        pages.open_connected_apps();
        pages.open_connected_apps();
        assert!(pages.take_connect_opened());
        assert!(!pages.take_connect_opened());
    }
}
