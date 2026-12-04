use std::{cell::RefCell, rc::Rc, sync::mpsc::Sender};

use browser_core::{EngineEvent, TabId};

use super::permissions::Permissions;

#[derive(Clone)]
pub(crate) struct Events(Rc<RefCell<Target>>);

struct Target {
    tab: TabId,
    sender: Sender<EngineEvent>,
    permissions: Permissions,
    /// Set once the page is discarded: nothing it reports afterwards, its close included, is
    /// sent, since the tab is still open in the model.
    silenced: bool,
}

impl Events {
    pub(crate) fn new(tab: TabId, sender: Sender<EngineEvent>, permissions: Permissions) -> Self {
        Self(Rc::new(RefCell::new(Target {
            tab,
            sender,
            permissions,
            silenced: false,
        })))
    }

    pub(crate) fn retarget(
        &self,
        tab: TabId,
        sender: Sender<EngineEvent>,
        permissions: Permissions,
    ) {
        *self.0.borrow_mut() = Target {
            tab,
            sender,
            permissions,
            silenced: false,
        };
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
