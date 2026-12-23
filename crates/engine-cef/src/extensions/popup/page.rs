//! What an extension's popup page tells Sid on Windows: the size it asks for (Chromium's
//! auto-resize, or the page's own measuring on its console) and Escape. The Mac's handlers are
//! its own, in `popup.rs`.

use std::{cell::Cell, rc::Rc};

use cef::*;

use super::{MAX_SIZE, MIN_SIZE, SIZE_WORD, clamp_size, measuring_script, parse_size};

/// What the popup's page tells the window.
pub(super) struct State {
    pub(super) size: Cell<(f64, f64)>,
    /// Chromium sizes the page to what it holds (auto-resize, as Chrome's popup does), and has
    /// said so: the page's own measuring on its console is not listened to any more.
    pub(super) auto: Cell<bool>,
    /// Escape was pressed in the page.
    pub(super) escape: Cell<bool>,
}

/// A hairline round the popup on Windows, where a child window has no shadow to set it off from the
/// page under it. Set through the element's style, which a page's content policy allows.
const EDGE_SCRIPT: &str = r#"(function () {
    if (window.__sidPopupEdge) { return; }
    window.__sidPopupEdge = true;
    var edge = document.createElement('div');
    Object.assign(edge.style, {
        position: 'fixed', inset: '0', boxSizing: 'border-box', pointerEvents: 'none',
        border: '1px solid rgba(128, 128, 128, 0.5)', borderRadius: '8px', zIndex: '2147483647'
    });
    document.documentElement.appendChild(edge);
})();"#;

/// Asks Chromium to lay the popup's page out at the size it needs between Chrome's bounds, and to
/// say that size (`on_auto_resize`).
pub(super) fn auto_resize(host: &BrowserHost) {
    host.set_auto_resize_enabled(
        1,
        Some(&Size {
            width: MIN_SIZE.0 as i32,
            height: MIN_SIZE.1 as i32,
        }),
        Some(&Size {
            width: MAX_SIZE.0 as i32,
            height: MAX_SIZE.1 as i32,
        }),
    );
}

wrap_display_handler! {
    struct PopupDisplay { state: Rc<State> }
    impl DisplayHandler {
        fn on_console_message(
            &self,
            _browser: Option<&mut Browser>,
            _level: LogSeverity,
            message: Option<&CefString>,
            _source: Option<&CefString>,
            _line: i32,
        ) -> i32 {
            match message.map(ToString::to_string).as_deref().and_then(parse_size) {
                Some(size) => {
                    if !self.state.auto.get() {
                        self.state.size.set(size);
                    }
                    1
                }
                None => i32::from(message.is_some_and(|message| message.to_string().starts_with(SIZE_WORD))),
            }
        }

        // The size the page lays out at when it is free to take what it needs, between
        // Chrome's bounds: the window follows it.
        fn on_auto_resize(&self, _browser: Option<&mut Browser>, new_size: Option<&Size>) -> i32 {
            let Some(size) = new_size.filter(|size| size.width > 0 && size.height > 0) else {
                return 0;
            };
            self.state.auto.set(true);
            self.state
                .size
                .set(clamp_size(f64::from(size.width), f64::from(size.height)));
            1
        }
    }
}

wrap_load_handler! {
    struct PopupLoad {}
    impl LoadHandler {
        fn on_load_end(&self, _browser: Option<&mut Browser>, frame: Option<&mut Frame>, _status: i32) {
            if let Some(frame) = frame.filter(|frame| frame.is_main() == 1) {
                let address = CefString::from(&frame.url());
                frame.execute_java_script(
                    Some(&CefString::from(measuring_script())),
                    Some(&address),
                    0,
                );
                let edge = CefString::from(EDGE_SCRIPT);
                frame.execute_java_script(Some(&edge), Some(&address), 0);
            }
        }
    }
}

wrap_keyboard_handler! {
    struct PopupKeys { state: Rc<State> }
    impl KeyboardHandler {
        fn on_pre_key_event(
            &self,
            _browser: Option<&mut Browser>,
            event: Option<&KeyEvent>,
            _os_event: crate::client::keyboard::NativeKeyEvent<'_>,
            _is_keyboard_shortcut: Option<&mut i32>,
        ) -> i32 {
            // Escape closes the popup, as it closes Chrome's.
            if event.is_some_and(|event| {
                event.windows_key_code == 27
                    && matches!(event.type_, KeyEventType::RAWKEYDOWN | KeyEventType::KEYDOWN)
            }) {
                self.state.escape.set(true);
                return 1;
            }
            0
        }
    }
}

wrap_client! {
    pub(super) struct PopupClient { state: Rc<State> }
    impl Client {
        fn display_handler(&self) -> Option<DisplayHandler> {
            Some(PopupDisplay::new(self.state.clone()))
        }

        fn load_handler(&self) -> Option<LoadHandler> {
            Some(PopupLoad::new())
        }

        fn keyboard_handler(&self) -> Option<KeyboardHandler> {
            Some(PopupKeys::new(self.state.clone()))
        }
    }
}
