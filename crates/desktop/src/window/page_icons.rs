//! What the window does with the icon a page sends: its tab wears it (`favicons`), and a bookmark
//! of it, or of its site, keeps it (`icons::KeptIcons`), in step with the site from then on.

use browser_core::TabId;
use gpui::{AnyElement, Context, Window, img, prelude::*, px};

use super::{BrowserWindow, favicons::same_site};
use crate::icons::site_icon;

impl BrowserWindow {
    /// The page in `tab` at `address` sent its icon. It is taken while the tab is still on the
    /// site the icon came from.
    pub(super) fn page_sent_icon(
        &mut self,
        tab: TabId,
        address: String,
        png: &[u8],
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let still_there = self
            .tabs
            .iter()
            .any(|item| item.id == tab && same_site(&item.address, &address));
        if !still_there {
            return;
        }
        self.keep_bookmark_icon(&address, png, window, cx);
        if self.favicons.update(tab, address, png, window) {
            cx.notify();
        }
    }

    fn keep_bookmark_icon(
        &mut self,
        address: &str,
        png: &[u8],
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        // A private window shows the kept icons and writes none.
        if self.kind.is_private() {
            return;
        }
        let Some(replaced) = self
            .disk
            .as_ref()
            .and_then(|disk| disk.icons().sent(address, png, &self.profile.bookmarks))
        else {
            return;
        };
        for image in replaced {
            cx.drop_image(image, Some(window));
        }
        // The profile's other windows draw the same bookmarks.
        cx.refresh_windows();
    }

    /// The icon of a bookmarked page: the one kept for it or for its site, else what stands for
    /// the site until a page of it has been loaded.
    pub(crate) fn bookmark_icon(
        &self,
        address: &str,
        size: f32,
        ink: u32,
        dark: bool,
    ) -> AnyElement {
        match self.disk.as_ref().and_then(|disk| disk.icons().of(address)) {
            Some(image) => img(image)
                .size(px(size))
                .flex_none()
                .rounded(px((size * 0.25).round()))
                .into_any_element(),
            None => site_icon(address, size, ink, dark),
        }
    }
}
