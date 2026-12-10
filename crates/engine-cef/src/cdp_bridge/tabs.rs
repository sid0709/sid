//! Where a tab that a program asked for is opened: the window the person last used.

use std::sync::{Mutex, mpsc::Sender};

use browser_core::{EngineEvent, TabId};

static TARGET: Mutex<Option<(Sender<EngineEvent>, TabId)>> = Mutex::new(None);

/// Names the window a tab is opened in, and a tab of it (the same window that a page of
/// Chromium's own is opened in, `extensions/strays.rs`).
pub(crate) fn name(sender: &Sender<EngineEvent>, tab: TabId) {
    if let Ok(mut target) = TARGET.lock() {
        *target = Some((sender.clone(), tab));
    }
}

/// Asks that window for a tab at `address`. Whether it was asked: the tab is there a moment later.
pub(super) fn open(address: &str) -> bool {
    TARGET
        .lock()
        .ok()
        .and_then(|target| target.clone())
        .is_some_and(|(sender, tab)| {
            sender
                .send(EngineEvent::OpenTab(tab, address.to_owned()))
                .is_ok()
        })
}
