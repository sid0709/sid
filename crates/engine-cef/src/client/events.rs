use std::{cell::RefCell, rc::Rc, sync::mpsc::Sender};

use browser_core::{EngineEvent, TabId};

use super::permissions::Permissions;

#[derive(Clone)]
pub(crate) struct Events(Rc<RefCell<Target>>);

struct Target {
    tab: TabId,
    sender: Sender<EngineEvent>,
    permissions: Permissions,
}

impl Events {
    pub(crate) fn new(tab: TabId, sender: Sender<EngineEvent>, permissions: Permissions) -> Self {
        Self(Rc::new(RefCell::new(Target {
            tab,
            sender,
            permissions,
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
        };
    }

    pub(super) fn id(&self) -> TabId {
        self.0.borrow().tab
    }

    pub(super) fn send(&self, event: EngineEvent) {
        let _ = self.0.borrow().sender.send(event);
    }

    pub(crate) fn inactive(&self, paused: bool) {
        self.send(EngineEvent::Inactive(self.id(), paused));
    }

    pub(super) fn permissions(&self) -> Permissions {
        self.0.borrow().permissions.clone()
    }
}
