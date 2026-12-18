//! Files dropped on the parts of the window Sid draws itself: the start page, the tab strip, the
//! toolbar, the sidebar, and Full Agent. A page takes what is dropped on it, and Chromium asks for
//! the tabs itself (`engine-cef`'s `open_from_tab`); here no page is under the files, so the
//! window opens them.

use std::path::PathBuf;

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
        let addresses: Vec<String> = paths
            .iter()
            .filter_map(|path| self.engine.approve_dropped_file(path))
            .collect();
        engine_cef::diagnostic(
            "drop",
            &format!(
                "{} of {} files dropped on the window open in tabs",
                addresses.len(),
                paths.len()
            ),
        );
        let mut after = self.tabs.active().map(|tab| tab.id);
        let mut first = None;
        for address in addresses {
            let id = match after {
                Some(reference) => self.tabs.open_after(reference, address),
                None => self.tabs.open(address),
            };
            first.get_or_insert(id);
            after = Some(id);
        }
        let Some(first) = first else {
            return;
        };
        if self.full_agent {
            self.show_browser(window, cx);
        }
        self.dismiss_popup();
        self.tabs.activate(first);
        self.selection_changed(window, cx);
        self.focus_page(window);
        cx.notify();
    }
}
