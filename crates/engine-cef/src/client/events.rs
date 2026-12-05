use std::{cell::RefCell, rc::Rc, sync::mpsc::Sender};

use browser_core::{EngineEvent, TabId};

use super::permissions::Permissions;
use crate::popups::PopupLink;

#[derive(Clone)]
pub(crate) struct Events(Rc<RefCell<Target>>);

struct Target {
    tab: TabId,
    sender: Sender<EngineEvent>,
    permissions: Permissions,
    /// The window's popups, where a popup this page opens is kept until its tab is shown.
    popups: PopupLink,
    /// Set once the page is discarded: nothing it reports afterwards, its close included, is
    /// sent, since the tab is still open in the model.
    silenced: bool,
}

impl Events {
    pub(crate) fn new(
        tab: TabId,
        sender: Sender<EngineEvent>,
        permissions: Permissions,
        popups: PopupLink,
    ) -> Self {
        Self(Rc::new(RefCell::new(Target {
            tab,
            sender,
            permissions,
            popups,
            silenced: false,
        })))
    }

    /// Where a page this one opened reports: the same window, under its own tab.
    pub(crate) fn for_tab(&self, tab: TabId) -> Self {
        let target = self.0.borrow();
        Self::new(
            tab,
            target.sender.clone(),
            target.permissions.clone(),
            target.popups.clone(),
        )
    }

    pub(crate) fn retarget(
        &self,
        tab: TabId,
        sender: Sender<EngineEvent>,
        permissions: Permissions,
        popups: PopupLink,
    ) {
        *self.0.borrow_mut() = Target {
            tab,
            sender,
            permissions,
            popups,
            silenced: false,
        };
    }

    pub(crate) fn popups(&self) -> PopupLink {
        self.0.borrow().popups.clone()
    }

    pub(crate) fn silence(&self) {
        self.0.borrow_mut().silenced = true;
    }

    pub(crate) fn id(&self) -> TabId {
        self.0.borrow().tab
    }

    pub(crate) fn send(&self, event: EngineEvent) {
        let target = self.0.borrow();
        if !target.silenced {
            let _ = target.sender.send(event);
        }
    }

    pub(crate) fn inactive(&self, paused: bool) {
        self.send(EngineEvent::Inactive(self.id(), paused));
    }

    pub(super) fn permissions(&self) -> Permissions {
        self.0.borrow().permissions.clone()
    }
}
