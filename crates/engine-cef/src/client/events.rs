use std::{
    cell::RefCell,
    rc::Rc,
    sync::{
        Arc,
        atomic::{AtomicBool, Ordering},
        mpsc::Sender,
    },
};

use browser_core::{EngineEvent, TabId};
use cef::RunContextMenuCallback;

use super::permissions::Permissions;
use crate::popups::PopupLink;

/// A page's way to its window. The third part says whether the Web Store's install button says
/// Sid's name on this page; it is shared with the page's requests (`PageRules::store_words`), which
/// Chromium's IO thread reads.
#[derive(Clone)]
pub(crate) struct Events(
    Rc<RefCell<Target>>,
    crate::threats::NavigationReporter,
    Arc<AtomicBool>,
);

struct Target {
    tab: TabId,
    sender: Sender<EngineEvent>,
    permissions: Permissions,
    /// The window's popups, where a popup this page opens is kept until its tab is shown.
    popups: PopupLink,
    /// Set once the page is discarded: nothing it reports afterwards, its close included, is
    /// sent, since the tab is still open in the model.
    silenced: bool,
    /// The origin a web app's window stays on, when this page belongs to one: a link to another
    /// origin that the person follows is handed to the shell instead of being followed here.
    scope: Option<String>,
    /// What runs the entry of the page menu that the person picks (an extension's), until the menu
    /// is settled: Chromium waits for it. Dropping it, which is what a new menu, a retarget and
    /// the page's end do, cancels the menu.
    menu: Option<RunContextMenuCallback>,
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
                scope: None,
                menu: None,
            })),
            navigation,
            Arc::new(AtomicBool::new(true)),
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
        drop(target);
        events.set_store_words(self.store_words());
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
        let scope = self.0.borrow().scope.clone();
        *self.0.borrow_mut() = Target {
            tab,
            sender,
            permissions,
            popups,
            silenced: false,
            scope,
            menu: None,
        };
    }

    /// Whether the Web Store's install button says Sid's name on this page.
    /// Whether the Web Store's install button says Sid's name on this page: not in a private
    /// window, and not on a page an agent works on, which reads the Store as the Store wrote it.
    pub(crate) fn store_words(&self) -> bool {
        self.2.load(Ordering::Relaxed)
    }

    pub(crate) fn set_store_words(&self, say: bool) {
        self.2.store(say, Ordering::Relaxed);
    }

    /// The switch of `store_words`, for the page's requests.
    pub(crate) fn store_words_switch(&self) -> Arc<AtomicBool> {
        self.2.clone()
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

    /// Keeps the callback of the page menu Chromium is waiting on. The one held before is dropped,
    /// which cancels that menu.
    pub(crate) fn hold_menu(&self, callback: RunContextMenuCallback) {
        let before = self.0.borrow_mut().menu.replace(callback);
        // Dropped here, after the borrow ended: cancelling makes Chromium call back.
        drop(before);
    }

    /// The callback of the page menu, if one waits: whoever takes it settles the menu.
    pub(crate) fn take_menu(&self) -> Option<RunContextMenuCallback> {
        self.0.borrow_mut().menu.take()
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
