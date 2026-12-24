//! The pages follow the window's layout the moment it is drawn.
//!
//! A page is a view of its own over the window (a window of its own, for a page of Chrome style
//! on a Mac). The window's regular poll puts it where the layout last drew it, which is up to a
//! poll later than the frame: while the window is resized the page lagged behind its frame and
//! the edges shook. Each frame now ends with the pages on show put where that frame drew them,
//! right after the frame and before the system shows it, since it is done in the same turn.
//!
//! A frame that shows another tab, or something in place of its page, has the window tick right after
//! it, which puts the page that belongs there in front (`place_pages.rs`).

use browser_core::TabId;
use engine_cef::Viewport;
use gpui::{Context, IntoElement, Styled as _, canvas};

use super::BrowserWindow;

impl BrowserWindow {
    /// Drawn last in the window: once the frame is drawn, the pages on show go where it put them.
    pub(super) fn layout_follower(&self, cx: &Context<Self>) -> impl IntoElement + use<> {
        let view = cx.weak_entity();
        canvas(
            |_, _, _| (),
            move |_, _, _, cx| {
                let view = view.clone();
                // After the frame: the window is busy while it draws.
                cx.defer(move |cx| {
                    let _ = view.update(cx, |browser, _| browser.follow_page_layout());
                });
            },
        )
        .absolute()
        .size_0()
    }

    fn follow_page_layout(&mut self) {
        if self.closing {
            return;
        }
        if self.engine.shown_pages()[0] != self.page_in_front() {
            super::bell::ring();
        }
        if self.full_agent || self.tab_overview.is_open() || self.private_lock.locked() {
            return;
        }
        for id in self.engine.shown_pages().into_iter().flatten() {
            if let Some(viewport) = self.shown_page_bounds(id) {
                self.engine.follow_layout(id, viewport);
            }
        }
    }

    /// Where the last frame drew the page of `id`, which is on show: in a link's preview, or in
    /// the page area.
    fn shown_page_bounds(&self, id: TabId) -> Option<Viewport> {
        if let Some((page, bounds)) = self.link_preview_page() {
            return (page == id).then_some(bounds);
        }
        self.viewport.bounds_for(id)
    }
}
