//! Files dropped on the parts of the window Sid draws itself: the start page, the tab strip, the
//! toolbar, the sidebar, and Full Agent. A page takes what is dropped on it, and Chromium asks for
//! the tabs itself (`engine-cef`'s `open_from_tab`); here no page is under the files, so the
//! window opens them.

use std::path::{Path, PathBuf};

use browser_core::TabId;
use gpui::{Context, Window};

use super::BrowserWindow;

impl BrowserWindow {
    /// Opens each dropped file in a tab of its own, in the order they were dragged, after the tab
    /// in front, and shows the first: in the browser, when they were dropped on Full Agent. A file
    /// opens only once the engine has approved it as the start of a tab: a whole path of this
    /// computer that was dropped on Sid.
    pub(crate) fn open_dropped_files(
        &mut self,
        paths: &[PathBuf],
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let tabs = self.file_tabs(paths);
        engine_cef::diagnostic(
            "drop",
            &format!(
                "{} of {} files dropped on the window open in tabs",
                tabs.len(),
                paths.len()
            ),
        );
        if let Some(first) = tabs.first() {
            self.show_file_tab(*first, window, cx);
        }
    }

    /// Opens a file of the chat numbered `chat` in a tab, with the chat still beside it. Whether it opened.
    pub(crate) fn open_file(
        &mut self,
        path: &Path,
        chat: u64,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> bool {
        let Some(tab) = self.file_tabs(&[path.to_owned()]).pop() else {
            return false;
        };
        self.with_chat(chat, |browser| browser.sidebar.shows_beside(tab));
        self.show_file_tab(tab, window, cx);
        true
    }

    /// A tab for each of these files that can be opened, after the tab in front.
    fn file_tabs(&mut self, paths: &[PathBuf]) -> Vec<TabId> {
        let addresses: Vec<String> = paths
            .iter()
            .filter_map(|path| self.engine.approve_dropped_file(path))
            .collect();
        let mut after = self.tabs.active().map(|tab| tab.id);
        let open = |address| {
            let tab = match after {
                Some(reference) => self.tabs.open_after(reference, address),
                None => self.tabs.open(address),
            };
            after = Some(tab);
            tab
        };
        addresses.into_iter().map(open).collect()
    }

    /// Brings the tab of a file to the front: in the browser, when Full Agent is shown.
    fn show_file_tab(&mut self, tab: TabId, window: &mut Window, cx: &mut Context<Self>) {
        if self.full_agent {
            self.show_browser(window, cx);
        }
        self.dismiss_popup();
        self.tabs.activate(tab);
        self.selection_changed(window, cx);
        self.focus_page(window);
        cx.notify();
    }
}
