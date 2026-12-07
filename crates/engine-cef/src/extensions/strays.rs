//! Windows Chromium's own UI makes without being asked: an extension that opens a page of its own
//! when it is installed (`chrome.tabs.create`), a link from one of Chromium's pages. CEF asks the
//! browser process for a client for such a browser (`CefBrowserProcessHandler::GetDefaultClient`);
//! with none the browser is unmanaged and keeps Sid from shutting down until someone closes it.
//! The window is shown as Chromium made it. Sid only keeps track, so that quitting closes it.
//!
//! Only the engine's own thread (CEF's UI thread) makes and ends these browsers.

use std::cell::RefCell;

use cef::*;

thread_local! {
    static STRAYS: RefCell<Vec<Browser>> = const { RefCell::new(Vec::new()) };
}

wrap_life_span_handler! {
    struct StrayLifespan {}
    impl LifeSpanHandler {
        fn on_after_created(&self, browser: Option<&mut Browser>) {
            if let Some(browser) = browser {
                STRAYS.with_borrow_mut(|strays| strays.push(browser.clone()));
            }
        }

        fn on_before_close(&self, browser: Option<&mut Browser>) {
            if let Some(browser) = browser {
                let id = browser.identifier();
                STRAYS.with_borrow_mut(|strays| strays.retain(|stray| stray.identifier() != id));
            }
        }
    }
}

wrap_client! {
    struct Stray {}
    impl Client {
        fn life_span_handler(&self) -> Option<LifeSpanHandler> {
            Some(StrayLifespan::new())
        }
    }
}

/// The client of a browser Chromium makes by itself.
pub(crate) fn client() -> Client {
    Stray::new()
}

/// Closes every such browser that is still open: Sid is quitting.
pub(crate) fn close_all() {
    let strays = STRAYS.with_borrow(Clone::clone);
    for stray in strays {
        if let Some(host) = stray.host() {
            host.close_browser(1);
        }
    }
}
