//! The rows of the task manager page. Chromium's task manager may only be read on the thread
//! that owns the browser, which is this one: so while a tab of this window shows the page, the rows
//! are read here about once a second and handed to the page, which the window draws again.

use std::time::Duration;

use gpui::Context;

use super::BrowserWindow;

/// The address the page is shown at, and the longest its rows are left before they are read again.
const PAGE: &str = "sid://settings/system/tasks";
const EVERY: Duration = Duration::from_millis(900);

impl BrowserWindow {
    pub(super) fn publish_tasks(&self, cx: &mut Context<Self>) {
        // A private window shows nothing of it, since the list covers every window.
        if self.kind.is_private()
            || !self.tabs.iter().any(|tab| tab.address.starts_with(PAGE))
            || !self.internal_pages.tasks_older_than(EVERY)
        {
            return;
        }
        self.internal_pages
            .set_tasks(engine_cef::Engine::browser_tasks());
        cx.notify();
    }
}
