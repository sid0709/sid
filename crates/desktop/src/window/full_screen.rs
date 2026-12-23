//! The window over the whole screen: F11, and a page that asks for the screen (a video's button).
//! On Windows the page's window is inside Sid's and cannot leave it, so the window takes the
//! screen with only the page on it; on macOS the page's window goes over the screen by itself.

use browser_core::TabId;
use gpui::{AnyElement, Context, IntoElement, Window, div, prelude::*, rgb};

use super::BrowserWindow;

impl BrowserWindow {
    /// F11: over the screen and back. While a page has the screen, it is asked to give it back.
    pub(super) fn toggle_full_screen(&mut self, window: &mut Window) {
        match self.page_full_screen {
            Some((tab, _)) => self.engine.exit_full_screen(tab),
            None => window.toggle_fullscreen(),
        }
    }

    /// The page of `tab` took the screen (`on`) or gave it back.
    pub(super) fn full_screen_page(
        &mut self,
        tab: TabId,
        on: bool,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if !cfg!(target_os = "windows") {
            return;
        }
        if on
            && self.page_full_screen.is_none()
            && self.tabs.active().is_some_and(|active| active.id == tab)
        {
            // Whether the window has to give the screen back after.
            let taken = !window.is_fullscreen();
            if taken {
                window.toggle_fullscreen();
            }
            self.page_full_screen = Some((tab, taken));
        } else if !on
            && let Some((page, taken)) = self.page_full_screen
            && page == tab
        {
            self.page_full_screen = None;
            if taken && window.is_fullscreen() {
                window.toggle_fullscreen();
            }
        }
        cx.notify();
    }

    /// Whether the tab in front has the screen: then the window shows nothing but it.
    pub(crate) fn page_has_screen(&self) -> bool {
        self.page_full_screen
            .is_some_and(|(tab, _)| self.tabs.active().is_some_and(|active| active.id == tab))
    }

    /// The page alone, over the window; the window's keys still work.
    pub(super) fn page_only_view(
        &mut self,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        // Windows: a menu's panel goes with the chrome it stood by.
        #[cfg(target_os = "windows")]
        self.menu_panel.sync(None, window, cx);
        let palette = self.chrome_palette();
        let width = window.viewport_size().width.to_f64() as f32;
        let page = self.viewport.render(self, width, palette, window, cx);
        self.shortcut_handlers(self.key_handlers(cx), cx)
            .size_full()
            .bg(rgb(0x000000))
            .flex()
            .flex_col()
            .child(div().flex_1().min_h_0().flex().flex_col().child(page))
            .into_any_element()
    }
}
