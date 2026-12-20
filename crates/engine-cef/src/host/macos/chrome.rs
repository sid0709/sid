//! A page of Chrome style on macOS.
//!
//! Chrome style, which Chromium's extension system needs, cannot be made inside a view of the
//! application: CEF gives Alloy style to every browser that has a parent view (`cef_types_mac.h`,
//! `runtime_style`; issue #3294). On a Mac it comes only as a window of CEF's Views framework. So
//! a page is a frameless Views window, made a child window of Sid's own and kept over the
//! rectangle the page is shown in. It moves with Sid's window and is drawn above it. The page's
//! AppKit container, which `PageHost` still makes, stays hidden and measures the rectangle.
//! `docs/chrome-runtime.md` has the reasons and the risks.
//!
//! Chrome style keeps the native frame on a Views window whatever `IsFrameless` says (the
//! reference browser's log on CEF 154: style mask `0xf`), so the frame is taken off once, before
//! the window is first shown.

use std::{
    cell::{Cell, RefCell},
    rc::Rc,
};

use cef::*;

use crate::popups::PopupLink;

/// `NSWindowStyleMaskBorderless` and `NSWindowStyleMaskTitled`.
const STYLE_BORDERLESS: usize = 0;
const STYLE_TITLED: usize = 1;
/// `NSWindowAnimationBehaviorNone`.
const ANIMATION_NONE: isize = 2;
/// `NSWindowCollectionBehaviorFullScreenAuxiliary`: the window may sit over a window that is
/// in full screen.
const FULL_SCREEN_AUXILIARY: usize = 1 << 8;
/// `NSWindowAbove`.
const WINDOW_ABOVE: isize = 1;

/// What the Views delegates tell the page's owner.
#[derive(Default)]
pub(crate) struct Shared {
    /// The page's browser, once Chromium has made it. A Views window gets its browser a moment
    /// after the window is made.
    browser: RefCell<Option<Browser>>,
    /// The Views window is gone: closed from inside (`window.close()`, the person's close of a
    /// page Chromium handles itself) or by Sid.
    gone: Cell<bool>,
}

impl Shared {
    pub(crate) fn browser(&self) -> Option<Browser> {
        self.browser.borrow().clone()
    }

    pub(crate) fn gone(&self) -> bool {
        self.gone.get()
    }

    fn set_browser(&self, browser: Option<Browser>) {
        *self.browser.borrow_mut() = browser;
    }
}

wrap_browser_view_delegate! {
    struct PageView { shared: Rc<Shared>, popups: PopupLink }
    impl ViewDelegate {}
    impl BrowserViewDelegate {
        fn browser_runtime_style(&self) -> RuntimeStyle { RuntimeStyle::CHROME }

        // A popup's own view has a delegate of its own, which hears of the popup's browser and of
        // popups it opens in turn, and which the window's popups keep until the popup is taken in.
        fn delegate_for_popup_browser_view(
            &self,
            _view: Option<&mut BrowserView>,
            _settings: Option<&BrowserSettings>,
            _client: Option<&mut Client>,
            is_devtools: i32,
        ) -> Option<BrowserViewDelegate> {
            let shared = Rc::new(Shared::default());
            // Developer Tools get the window CEF makes (below), so theirs is not kept.
            if is_devtools == 0 {
                self.popups.note_popup_shared(shared.clone());
            }
            Some(PageView::new(shared, self.popups.clone()))
        }

        // The window of a popup is made here, hidden, and kept with its page until the popup's tab
        // is shown (`popups.rs`); Developer Tools get the window CEF makes.
        fn on_popup_browser_view_created(
            &self,
            _view: Option<&mut BrowserView>,
            popup: Option<&mut BrowserView>,
            is_devtools: i32,
        ) -> i32 {
            match popup {
                Some(popup) if is_devtools == 0 => i32::from(self.popups.adopt_view(popup)),
                _ => 0,
            }
        }

        // Sid has its own toolbar: none of Chrome's is over the page.
        fn chrome_toolbar_type(&self, _view: Option<&mut BrowserView>) -> ChromeToolbarType {
            ChromeToolbarType::NONE
        }

        fn on_browser_created(&self, _view: Option<&mut BrowserView>, browser: Option<&mut Browser>) {
            if let Some(browser) = browser {
                self.shared.set_browser(Some(browser.clone()));
            }
        }

        fn on_browser_destroyed(&self, _view: Option<&mut BrowserView>, _browser: Option<&mut Browser>) {
            self.shared.set_browser(None);
        }
    }
}

wrap_window_delegate! {
    struct PageWindow { view: BrowserView, shared: Rc<Shared> }
    impl ViewDelegate {}
    impl PanelDelegate {}
    impl WindowDelegate {
        fn window_runtime_style(&self) -> RuntimeStyle { RuntimeStyle::CHROME }

        fn is_frameless(&self, _window: Option<&mut Window>) -> i32 { 1 }

        // Sid sets the window's frame itself, to the page's rectangle.
        fn can_resize(&self, _window: Option<&mut Window>) -> i32 { 0 }

        fn initial_bounds(&self, _window: Option<&mut Window>) -> Rect {
            Rect { x: 0, y: 0, width: 800, height: 600 }
        }

        // The page's view is added once the frame is off (`ChromeWindow::adopt`): a view added here
        // would start a browser in a window that may have to be thrown away.
        fn on_window_created(&self, window: Option<&mut Window>) {
            if let Some(window) = window {
                window.set_to_fill_layout();
            }
        }

        fn on_window_destroyed(&self, _window: Option<&mut Window>) {
            self.shared.gone.set(true);
        }

        // The page may want to say something first (a form left half done); the window closes
        // when its browser agrees.
        fn can_close(&self, _window: Option<&mut Window>) -> i32 {
            self.view
                .browser()
                .and_then(|browser| browser.host())
                .map_or(1, |host| host.try_close_browser())
        }
    }
}

mod geometry;
mod mask;
mod notch;
mod window;

pub(crate) use geometry::is_parked;
pub(crate) use notch::poll as poll_notches;
pub(crate) use window::{ChromeWindow, hide_all};

#[cfg(test)]
mod tests;
