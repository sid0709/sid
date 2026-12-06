use std::{cell::RefCell, rc::Rc, sync::mpsc::Sender};

use browser_core::{EngineEvent, TabId};

use super::permissions::Permissions;
use crate::popups::PopupLink;

#[derive(Clone)]
pub(crate) struct Events(Rc<RefCell<Target>>, crate::threats::NavigationReporter);

struct Target {
    tab: TabId,
    sender: Sender<EngineEvent>,
    permissions: Permissions,
    /// The window's popups, where a popup this page opens is kept until its tab is shown.
    popups: PopupLink,
    /// Set once the page is discarded: nothing it reports afterwards, its close included, is
    /// sent, since the tab is still open in the model.
    silenced: bool,
    /// Whether the Web Store's install button says Sid's name on this page: not in a private
    /// window, and not on a page an agent works on, which reads the Store as the Store wrote it.
    store_words: bool,
    /// The origin a web app's window stays on, when this page belongs to one: a link to another
    /// origin that the person follows is handed to the shell instead of being followed here.
    scope: Option<String>,
}

impl Events {
    pub(crate) fn new(
        tab: TabId,
        sender: Sender<EngineEvent>,
        permissions: Permissions,
        popups: PopupLink,
    ) -> Self {
        let navigation = crate::threats::NavigationReporter::new(tab, sender.clone());
        Self(
            Rc::new(RefCell::new(Target {
                tab,
                sender,
                permissions,
                popups,
                silenced: false,
                store_words: true,
                scope: None,
            })),
            navigation,
        )
    }

    /// Where a page this one opened reports: the same window, under its own tab.
    pub(crate) fn for_tab(&self, tab: TabId) -> Self {
        let target = self.0.borrow();
        let events = Self::new(
            tab,
            target.sender.clone(),
            target.permissions.clone(),
            target.popups.clone(),
        );
        events.0.borrow_mut().store_words = target.store_words;
        events
    }

    pub(crate) fn retarget(
        &self,
        tab: TabId,
        sender: Sender<EngineEvent>,
        permissions: Permissions,
        popups: PopupLink,
    ) {
        self.1.retarget(tab, sender.clone());
        let (store_words, scope) = {
            let target = self.0.borrow();
            (target.store_words, target.scope.clone())
        };
        *self.0.borrow_mut() = Target {
            tab,
            sender,
            permissions,
            popups,
            silenced: false,
            store_words,
            scope,
        };
    }

    /// Whether the Web Store's install button says Sid's name on this page.
    pub(crate) fn store_words(&self) -> bool {
        self.0.borrow().store_words
    }

    pub(crate) fn set_store_words(&self, say: bool) {
        self.0.borrow_mut().store_words = say;
    }

    /// The origin of the web app this page belongs to, if it does.
    pub(crate) fn scope(&self) -> Option<String> {
        self.0.borrow().scope.clone()
    }

    pub(crate) fn set_scope(&self, scope: Option<String>) {
        self.0.borrow_mut().scope = scope;
    }

    pub(crate) fn popups(&self) -> PopupLink {
        self.0.borrow().popups.clone()
    }

    pub(crate) fn silence(&self) {
        self.1.navigate("");
        self.0.borrow_mut().silenced = true;
    }

    pub(crate) fn navigation_reporter(&self) -> crate::threats::NavigationReporter {
        self.1.clone()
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
