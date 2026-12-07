//! Pages of Chrome style on macOS: a page's Views window is made at once and its browser a moment
//! later, so the page is kept here until the browser has arrived (`host/macos/chrome.rs`).

use std::{
    io,
    rc::Rc,
    sync::{Arc, atomic::AtomicBool},
};

use super::Engine;
use crate::{client, host::PageHost, host::macos::chrome::Shared, page::Page, scheme::PageCounts};
use browser_core::TabId;

/// A page whose window is made and whose browser is not yet.
pub(super) struct PendingChrome {
    platform: PageHost,
    shared: Rc<Shared>,
    accepts_focus: Arc<AtomicBool>,
    events: client::Events,
    counts: Arc<PageCounts>,
    /// The address the page was asked to open, for the zoom the person chose for its site.
    target: String,
}

impl Engine {
    /// Keeps tab `id`'s page, whose window of Chrome style is made over `platform`'s container
    /// (`PageHost::start_chrome`). The page itself is made by `finish_chrome_page` once Chromium
    /// has made its browser.
    pub(super) fn hold_chrome_page(
        &mut self,
        id: TabId,
        target: String,
        platform: PageHost,
        events: client::Events,
        accepts_focus: Arc<AtomicBool>,
        counts: Arc<PageCounts>,
    ) -> io::Result<()> {
        let shared = platform
            .chrome_shared()
            .ok_or_else(|| io::Error::other("The page has no window of Chrome style."))?;
        self.chrome_pending.insert(
            id,
            PendingChrome {
                platform,
                shared,
                accepts_focus,
                events,
                counts,
                target,
            },
        );
        Ok(())
    }

    /// Completes the page of tab `id` when its browser has arrived. False while it has not; an
    /// error when its window went first.
    pub(super) fn finish_chrome_page(&mut self, id: TabId) -> io::Result<bool> {
        let Some(pending) = self.chrome_pending.get(&id) else {
            return Ok(true);
        };
        if pending.shared.gone() {
            self.chrome_pending.remove(&id);
            return Err(io::Error::other(
                "The page's window closed before it opened.",
            ));
        }
        let Some(browser) = pending.shared.browser() else {
            return Ok(false);
        };
        let Some(pending) = self.chrome_pending.remove(&id) else {
            return Ok(false);
        };
        let page = Page::new(
            browser,
            pending.platform,
            pending.accepts_focus,
            pending.events,
            pending.counts,
        );
        page.set_foreground(false);
        self.apply_zoom(&page, &pending.target);
        self.pages.insert(id, page);
        if self.has_identity() {
            self.apply_identity(id);
        }
        Ok(true)
    }
}
