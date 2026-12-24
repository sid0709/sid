//! An extension's toolbar button opens its popup page. Chromium shows that page in a bubble that
//! hangs from its own toolbar, which a page of Sid's has none of, and CEF has no way to ask for the
//! bubble. So the popup is the extension's page (`chrome-extension://<id>/<popup>`) in a window of
//! Chrome style of its own, under the button, that closes when the person goes back to the window
//! or to another application (`popup/focus.rs`)
//! (`docs/chrome-runtime.md`: such a page has a window of its own, so `chrome.tabs.query` with
//! `currentWindow` finds the popup itself, not the page under it).
//!
//! The Mac's window is below. Windows has its own, a child of Sid's window, with its own page
//! handlers (`popup/windows.rs`, `popup/page.rs`). Linux has none: the pure parts here are tested
//! everywhere.
#![cfg_attr(not(any(target_os = "macos", target_os = "windows")), allow(dead_code))]

#[cfg(target_os = "macos")]
mod focus;
#[cfg(target_os = "windows")]
mod page;
#[cfg(target_os = "windows")]
mod windows;

/// The popup's size when its page has not said how big it is, and how far it may shrink and grow:
/// Chrome's own bounds for an extension's popup (`ExtensionPopup::kMinSize`, `kMaxSize`).
const DEFAULT_SIZE: (f64, f64) = (360.0, 540.0);
const MIN_SIZE: (f64, f64) = (25.0, 25.0);
const MAX_SIZE: (f64, f64) = (800.0, 600.0);
/// What the popup page says on its console to tell its size.
const SIZE_WORD: &str = "sid-popup-size:";

/// Chromium's address for an extension's popup page: `popup` is the page named in the manifest,
/// relative to the extension's folder.
pub(crate) fn popup_address(id: &str, popup: &str) -> Option<String> {
    if !super::is_extension_id(id) {
        return None;
    }
    let path = popup.trim_start_matches("./");
    if path.is_empty()
        || path.starts_with('/')
        || path.contains('\\')
        || path.split(['/', '?', '#']).any(|part| part == "..")
    {
        return None;
    }
    Some(format!("chrome-extension://{id}/{path}"))
}

/// Where the popup's top left goes, in the window's points from its top left: under the point
/// pressed (its right edge near the point, as Chrome hangs a popup under its button), and inside
/// the window.
pub(crate) fn popup_origin(window: (f64, f64), anchor: (f64, f64), size: (f64, f64)) -> (f64, f64) {
    let x = (anchor.0 - size.0 + 24.0).clamp(8.0, (window.0 - size.0 - 8.0).max(8.0));
    let y = (anchor.1 + 14.0).clamp(0.0, (window.1 - size.1 - 8.0).max(0.0));
    (x.round(), y.round())
}

/// A size a page said, kept in what a popup may be.
pub(crate) fn clamp_size(width: f64, height: f64) -> (f64, f64) {
    (
        width.clamp(MIN_SIZE.0, MAX_SIZE.0).ceil(),
        height.clamp(MIN_SIZE.1, MAX_SIZE.1).ceil(),
    )
}

/// The size in a console message of the popup page (`sid-popup-size:360,480`), if it is one.
pub(crate) fn parse_size(message: &str) -> Option<(f64, f64)> {
    let numbers = message.trim().strip_prefix(SIZE_WORD)?;
    let (width, height) = numbers.split_once(',')?;
    let (width, height): (f64, f64) = (width.trim().parse().ok()?, height.trim().parse().ok()?);
    (width.is_finite() && height.is_finite() && width > 0.0 && height > 0.0)
        .then(|| clamp_size(width, height))
}

/// The script that tells the popup's size on its console: a body of its own width says how wide
/// the popup is and how tall, and one that fills the window leaves the default width.
fn measuring_script() -> &'static str {
    r#"(function () {
        if (window.__sidPopupSize) { return; }
        window.__sidPopupSize = true;
        var last = '';
        function report() {
            var body = document.body;
            if (!body) { return; }
            var box = body.getBoundingClientRect();
            var width = box.width >= window.innerWidth - 1 ? window.innerWidth : box.width;
            var height = Math.max(box.height, 0);
            var key = Math.ceil(width) + ',' + Math.ceil(height);
            if (key !== last && height > 0) { last = key; console.log('sid-popup-size:' + key); }
        }
        if (typeof ResizeObserver === 'function') {
            var watcher = new ResizeObserver(report);
            watcher.observe(document.documentElement);
            if (document.body) { watcher.observe(document.body); }
        }
        report();
        setTimeout(report, 250);
        setTimeout(report, 1000);
    })();"#
}

#[cfg(target_os = "macos")]
pub(crate) use mac::ExtensionPopup;
#[cfg(target_os = "windows")]
pub(crate) use windows::ExtensionPopup;

#[cfg(target_os = "macos")]
mod mac {
    use std::{
        cell::Cell,
        io,
        rc::Rc,
        time::{Duration, Instant},
    };

    use cef::*;
    use cocoa::{
        base::{id, nil},
        foundation::{NSPoint, NSRect, NSSize},
    };
    use objc::{msg_send, sel, sel_impl};
    use raw_window_handle::{RawWindowHandle, WindowHandle};

    use super::focus::key_window_kind;
    use super::{DEFAULT_SIZE, SIZE_WORD, clamp_size, measuring_script, parse_size, popup_origin};
    use crate::host::macos::chrome::ChromeWindow;

    /// What the popup's page tells the window.
    struct State {
        size: Cell<(f64, f64)>,
        /// Chromium sizes the page to what it holds (auto-resize, as Chrome's popup does), and has
        /// said so: the page's own measuring on its console is not listened to any more.
        auto: Cell<bool>,
        /// Escape was pressed in the page.
        escape: Cell<bool>,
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
                _os_event: *mut u8,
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
        struct PopupClient { state: Rc<State> }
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

    /// An extension's popup, open under its button.
    pub(crate) struct ExtensionPopup {
        window: ChromeWindow,
        host: id,
        state: Rc<State>,
        anchor: (f64, f64),
        opened: Instant,
        seen_key: Cell<bool>,
        /// The diagnostics log was told the keyboard went to another window and the popup stayed.
        told_elsewhere: Cell<bool>,
        placed: Cell<(f64, f64)>,
        /// The page this popup belongs to (`CefBrowser::GetIdentifier`), when Sid's own engine can
        /// be told: its "current window" is that page's window (`sid_engine.h`).
        owner: Option<i32>,
        /// The popup page's own browser id once the engine was told of it.
        attached: Cell<Option<i32>>,
        /// Chromium was asked to size the page to what it holds.
        sizing: Cell<bool>,
    }

    impl ExtensionPopup {
        /// Opens the popup page at `address` under `anchor` (a point of Sid's window, in points
        /// from its top left), in the storage of `context`. `owner` is the page the popup belongs
        /// to, where the engine can be told.
        pub(crate) fn open(
            parent: WindowHandle<'_>,
            anchor: (i32, i32),
            address: &str,
            context: &mut RequestContext,
            owner: Option<i32>,
        ) -> io::Result<Self> {
            let host = host_window(parent)
                .ok_or_else(|| io::Error::other("Sid's window is not an AppKit window."))?;
            let state = Rc::new(State {
                size: Cell::new(DEFAULT_SIZE),
                auto: Cell::new(false),
                escape: Cell::new(false),
            });
            let mut client = PopupClient::new(state.clone());
            let settings = BrowserSettings {
                background_color: 0xff_ff_ff_ff,
                ..Default::default()
            };
            // A popup of the popup is left to CEF's own window.
            let window = ChromeWindow::create(
                &mut client,
                address,
                &settings,
                context,
                crate::popups::PopupLink::default(),
            )?;
            let popup = Self {
                window,
                host,
                state,
                anchor: (f64::from(anchor.0), f64::from(anchor.1)),
                opened: Instant::now(),
                seen_key: Cell::new(false),
                told_elsewhere: Cell::new(false),
                placed: Cell::new((0.0, 0.0)),
                owner,
                attached: Cell::new(None),
                sizing: Cell::new(false),
            };
            popup.place();
            // Before the page's script runs, which may ask for the tab under it at once. A
            // browser that is not there yet is told at the first tick.
            popup.attach_to_owner();
            Ok(popup)
        }

        /// Puts the window under the button at the size the page asked for.
        fn place(&self) {
            let size = self.state.size.get();
            let (width, height) = clamp_size(size.0, size.1);
            // SAFETY: Sid's window is live while the popup is (the engine closes the popup with
            // the window) and this runs on the AppKit thread.
            unsafe {
                let content: id = msg_send![self.host, contentView];
                if content.is_null() {
                    return;
                }
                let bounds: NSRect = msg_send![content, bounds];
                let (x, y) = popup_origin(
                    (bounds.size.width, bounds.size.height),
                    self.anchor,
                    (width, height),
                );
                // AppKit measures from the bottom left.
                let in_window = NSRect::new(
                    NSPoint::new(x, bounds.size.height - y - height),
                    NSSize::new(width, height),
                );
                let screen: NSRect = msg_send![self.host, convertRectToScreen: in_window];
                self.window.place(self.host, screen, false);
                self.placed.set((width, height));
            }
        }

        /// Keeps the popup in step with what its page said, and says whether it is still open: it
        /// closes when Escape is pressed, when its page closes it, and when the keyboard goes to
        /// another window.
        pub(crate) fn tick(&self) -> bool {
            if self.window.shared().gone() || self.state.escape.get() {
                return false;
            }
            self.attach_to_owner();
            self.size_to_page();
            if self.state.size.get() != self.placed.get() {
                self.place();
            }
            if self.window.is_key() {
                self.seen_key.set(true);
                self.told_elsewhere.set(false);
            } else if self.seen_key.get() && self.opened.elapsed() > Duration::from_millis(300) {
                // As Chrome's: it closes when the person goes back to the window or to another
                // application. A window of Chromium's own taking the keyboard for a moment (one
                // an extension or a page makes) leaves it open.
                let (went_to, closes) = key_window_kind(self.host);
                if closes {
                    crate::diagnostics::line(
                        "popup",
                        &format!(
                            "closed {} ms after opening: the keyboard went to {went_to}",
                            self.opened.elapsed().as_millis()
                        ),
                    );
                    return false;
                }
                if !self.told_elsewhere.replace(true) {
                    crate::diagnostics::line(
                        "popup",
                        &format!("kept open: the keyboard went to {went_to}"),
                    );
                }
            }
            true
        }

        /// Asks Chromium, once the popup's page has its browser, to lay the page out at the size
        /// it needs between Chrome's bounds and to say that size (`on_auto_resize`), as Chrome's own
        /// popup is sized. A page measured only by its body was kept at the default width and cut
        /// off with a scroll bar under it (Highlight This, 2026-12-11).
        fn size_to_page(&self) {
            if self.sizing.get() {
                return;
            }
            let Some(host) = self
                .window
                .shared()
                .browser()
                .and_then(|browser| browser.host())
            else {
                return;
            };
            let (min, max) = (super::MIN_SIZE, super::MAX_SIZE);
            host.set_auto_resize_enabled(
                1,
                Some(&Size {
                    width: min.0 as i32,
                    height: min.1 as i32,
                }),
                Some(&Size {
                    width: max.0 as i32,
                    height: max.1 as i32,
                }),
            );
            self.sizing.set(true);
        }

        /// Tells Sid's own engine, once the popup's browser exists, whose popup it is, so that the
        /// extension's `chrome.tabs.query({currentWindow: true})` finds the page and not the
        /// popup. Tried once; stock CEF has nothing to tell.
        fn attach_to_owner(&self) {
            let Some(owner) = self.owner else { return };
            if self.attached.get().is_some() {
                return;
            }
            if let Some(browser) = self.window.shared().browser() {
                let id = browser.identifier();
                if crate::sid_engine::actions::attach_popup(id, owner) {
                    self.attached.set(Some(id));
                }
            }
        }

        pub(crate) fn close(&self) {
            if let Some(id) = self.attached.take() {
                crate::sid_engine::actions::detach_popup(id);
            }
            self.window.close();
        }
    }

    /// The window an AppKit window handle belongs to.
    fn host_window(parent: WindowHandle<'_>) -> Option<id> {
        let RawWindowHandle::AppKit(handle) = parent.as_raw() else {
            return None;
        };
        let view: id = handle.ns_view.as_ptr().cast();
        // SAFETY: GPUI supplies a live view on the AppKit thread.
        let window: id = unsafe { msg_send![view, window] };
        (window != nil).then_some(window)
    }
}

/// Where this system cannot show an extension's popup (Linux has no pages of Chrome style).
#[cfg(not(any(target_os = "macos", target_os = "windows")))]
pub(crate) fn unsupported() -> std::io::Error {
    std::io::Error::other("Extension popups are not available on this system yet.")
}

#[cfg(test)]
mod tests {
    use super::*;

    const ID: &str = "nngceckbapebfimnlniiiahkandclblb";

    #[test]
    fn the_popup_address_is_the_extensions_own_page() {
        assert_eq!(
            popup_address(ID, "popup/index.html").as_deref(),
            Some("chrome-extension://nngceckbapebfimnlniiiahkandclblb/popup/index.html")
        );
        assert_eq!(
            popup_address(ID, "./popup.html?mode=1").as_deref(),
            Some("chrome-extension://nngceckbapebfimnlniiiahkandclblb/popup.html?mode=1")
        );
        assert_eq!(popup_address("short", "popup.html"), None);
        assert_eq!(popup_address(ID, ""), None);
        assert_eq!(popup_address(ID, "/etc/passwd"), None);
        assert_eq!(popup_address(ID, "../other.html"), None);
        assert_eq!(popup_address(ID, "a/../../b.html"), None);
        assert_eq!(popup_address(ID, "a\\b.html"), None);
    }

    #[test]
    fn the_popup_hangs_under_the_button_inside_the_window() {
        // Under a button near the right edge: its right side near the pointer.
        assert_eq!(
            popup_origin((1200.0, 800.0), (1100.0, 30.0), (360.0, 400.0)),
            (764.0, 44.0)
        );
        // A button near the left edge keeps the popup inside.
        assert_eq!(
            popup_origin((1200.0, 800.0), (40.0, 30.0), (360.0, 400.0)),
            (8.0, 44.0)
        );
        // A tall popup is lifted so that it stays in the window.
        assert_eq!(
            popup_origin((1200.0, 500.0), (1100.0, 30.0), (360.0, 480.0)),
            (764.0, 12.0)
        );
        // A window smaller than the popup still gives a position.
        assert_eq!(
            popup_origin((300.0, 300.0), (200.0, 30.0), (360.0, 400.0)),
            (8.0, 0.0)
        );
    }

    #[test]
    fn a_size_the_page_says_is_kept_in_bounds() {
        assert_eq!(parse_size("sid-popup-size:360,480"), Some((360.0, 480.0)));
        assert_eq!(parse_size(" sid-popup-size:10,10 "), Some(MIN_SIZE));
        assert_eq!(parse_size("sid-popup-size:5000,5000"), Some(MAX_SIZE));
        assert_eq!(parse_size("sid-popup-size:360"), None);
        assert_eq!(parse_size("sid-popup-size:a,b"), None);
        assert_eq!(parse_size("sid-popup-size:-1,100"), None);
        assert_eq!(parse_size("hello"), None);
    }
}
