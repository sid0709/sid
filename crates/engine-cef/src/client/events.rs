use std::{
    cell::RefCell,
    rc::Rc,
    sync::{
        Arc,
        atomic::{AtomicBool, Ordering},
        mpsc::Sender,
    },
};

use browser_core::{EngineEvent, LinkTarget, TabId};
use cef::{RunContextMenuCallback, WindowOpenDisposition};

use super::{drops::Drops, permissions::Permissions};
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
    /// The files dropped on Sid, when this page is one a tab shows: a file dropped on it opens in
    /// a tab of its own (`opens_dropped_file`).
    drops: Option<Drops>,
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
                drops: None,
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
        let (scope, drops) = {
            let target = self.0.borrow();
            (target.scope.clone(), target.drops.clone())
        };
        *self.0.borrow_mut() = Target {
            tab,
            sender,
            permissions,
            popups,
            silenced: false,
            scope,
            menu: None,
            drops,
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

    pub(crate) fn set_drops(&self, drops: Drops) {
        self.0.borrow_mut().drops = Some(drops);
    }

    /// Whether `address` is a file dropped on the page. Chromium opens what is dropped in a tab of
    /// its own (the first in front, the others behind), and asks the embedder to do it. It is
    /// then not opened here: the shell is handed the file as a tab to open.
    pub(crate) fn opens_dropped_file(
        &self,
        address: &str,
        disposition: WindowOpenDisposition,
    ) -> bool {
        let target = match disposition {
            WindowOpenDisposition::NEW_FOREGROUND_TAB => LinkTarget::Foreground,
            WindowOpenDisposition::NEW_BACKGROUND_TAB => LinkTarget::Background,
            _ => return false,
        };
        let drops = self.0.borrow().drops.clone();
        let Some(address) = drops.and_then(|drops| drops.approve(address)) else {
            return false;
        };
        self.send(EngineEvent::OpenLink(self.id(), address, target));
        true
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

#[cfg(test)]
mod tests {
    use super::*;

    fn page() -> (Events, std::sync::mpsc::Receiver<EngineEvent>) {
        let mut tabs = browser_core::Tabs::default();
        let tab = tabs.open("https://example.org/".into());
        let (sender, events) = std::sync::mpsc::channel();
        let page = Events::new(tab, sender, Default::default(), Default::default());
        page.set_drops(Drops::default());
        (page, events)
    }

    #[test]
    fn dropped_files_are_handed_to_the_shell_as_tabs_the_first_in_front() {
        let (page, events) = page();
        assert!(page.opens_dropped_file(
            "file:///Users/a/one.mp4",
            WindowOpenDisposition::NEW_FOREGROUND_TAB
        ));
        assert!(page.opens_dropped_file(
            "file:///Users/a/two.png",
            WindowOpenDisposition::NEW_BACKGROUND_TAB
        ));
        let opened: Vec<_> = events
            .try_iter()
            .map(|event| match event {
                EngineEvent::OpenLink(_, address, target) => (address, target),
                other => panic!("unexpected event {other:?}"),
            })
            .collect();
        assert_eq!(
            opened,
            [
                ("file:///Users/a/one.mp4".to_owned(), LinkTarget::Foreground),
                ("file:///Users/a/two.png".to_owned(), LinkTarget::Background),
            ],
        );
    }

    #[test]
    fn nothing_but_a_file_opened_in_a_tab_is_taken() {
        let (page, events) = page();
        let tab = WindowOpenDisposition::NEW_FOREGROUND_TAB;
        assert!(!page.opens_dropped_file("https://example.org/", tab));
        assert!(!page.opens_dropped_file("file://server/share/a.mp4", tab));
        // The same file asked for in the page itself is the page's own navigation.
        assert!(!page.opens_dropped_file(
            "file:///Users/a/one.mp4",
            WindowOpenDisposition::CURRENT_TAB
        ));
        assert!(
            !page.opens_dropped_file("file:///Users/a/one.mp4", WindowOpenDisposition::NEW_POPUP)
        );
        assert!(events.try_recv().is_err());
    }

    #[test]
    fn a_page_without_drops_takes_no_file() {
        let mut tabs = browser_core::Tabs::default();
        let tab = tabs.open("https://example.org/".into());
        let (sender, events) = std::sync::mpsc::channel();
        let page = Events::new(tab, sender, Default::default(), Default::default());
        assert!(!page.opens_dropped_file(
            "file:///Users/a/one.mp4",
            WindowOpenDisposition::NEW_FOREGROUND_TAB
        ));
        assert!(events.try_recv().is_err());
    }
}
