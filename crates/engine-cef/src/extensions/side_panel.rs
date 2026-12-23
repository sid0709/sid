//! An extension's side panel (`chrome.sidePanel`: Acorn, Monica and the other "sidebar"
//! extensions). Chrome shows the panel's page in a column at the right of its window, which a page
//! of Sid's has none of, and stock CEF has no place for it (`docs/engine-patches.md`, "Side
//! panels"). So the panel is the extension's page (`chrome-extension://<id>/<side_panel>`) in a
//! window of Chrome style of its own, laid over the column Sid's window keeps for it at the right
//! of the page, as Developer Tools are docked there.
//!
//! It comes in as Chrome's does, without a flash: the window is put over the column out of sight
//! and deaf to the mouse (and without taking the keyboard), and once the page has loaded and drawn
//! itself it fades in. Closed, it is kept out of sight for a while (`runtime/extension_panel.rs`),
//! so that opening it again shows it at once, as it was.
//!
//! The page's "current window" is the page in front, where Sid's own engine can be told
//! (`sid_engine_extension_popup_attach`), and follows the tab in front as it changes: what the
//! panel asks of "this tab" is asked of that page, as in Chrome. A link the panel opens in a new
//! window becomes a tab of Sid's.
//!
//! The Mac's window is below. Windows has its own, a child of Sid's window, with its own page
//! handlers (`side_panel/windows.rs`, `side_panel/page.rs`). Linux cannot open one.
#![cfg_attr(not(any(target_os = "macos", target_os = "windows")), allow(dead_code))]

#[cfg(target_os = "windows")]
mod page;
#[cfg(target_os = "windows")]
mod windows;

#[cfg(target_os = "macos")]
pub(crate) use mac::ExtensionPanel;
#[cfg(target_os = "windows")]
pub(crate) use windows::ExtensionPanel;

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

    use crate::{Viewport, host::macos::chrome::ChromeWindow};

    /// How long the page is given to draw itself once it has loaded, and how long it fades in.
    const SETTLE: Duration = Duration::from_millis(60);
    const FADE: Duration = Duration::from_millis(160);

    wrap_load_handler! {
        struct PanelLoad { loaded: Rc<Cell<bool>> }
        impl LoadHandler {
            fn on_load_end(&self, _browser: Option<&mut Browser>, frame: Option<&mut Frame>, _status: i32) {
                if frame.is_some_and(|frame| frame.is_main() == 1) {
                    self.loaded.set(true);
                }
            }
        }
    }

    wrap_life_span_handler! {
        struct PanelLinks {}
        impl LifeSpanHandler {
            // A page the panel opens in a new window or tab is a tab of Sid's, not a window of
            // Chromium's beside it.
            fn on_before_popup(
                &self,
                _browser: Option<&mut Browser>,
                _frame: Option<&mut Frame>,
                _popup_id: ::std::os::raw::c_int,
                target_url: Option<&CefString>,
                _target_frame_name: Option<&CefString>,
                _target_disposition: WindowOpenDisposition,
                _user_gesture: ::std::os::raw::c_int,
                _popup_features: Option<&PopupFeatures>,
                _window_info: Option<&mut WindowInfo>,
                _client: Option<&mut Option<Client>>,
                _settings: Option<&mut BrowserSettings>,
                _extra_info: Option<&mut Option<DictionaryValue>>,
                _no_javascript_access: Option<&mut ::std::os::raw::c_int>,
            ) -> ::std::os::raw::c_int {
                let address = target_url.map(ToString::to_string).unwrap_or_default();
                i32::from(crate::extensions::open_in_sid_tab(&address))
            }
        }
    }

    wrap_client! {
        struct PanelClient { loaded: Rc<Cell<bool>> }
        impl Client {
            fn life_span_handler(&self) -> Option<LifeSpanHandler> {
                Some(PanelLinks::new())
            }

            fn load_handler(&self) -> Option<LoadHandler> {
                Some(PanelLoad::new(self.loaded.clone()))
            }
        }
    }

    /// An extension's side panel, open beside the page.
    pub(crate) struct ExtensionPanel {
        window: ChromeWindow,
        host: id,
        /// The extension whose panel it is.
        extension: String,
        /// The page it opened with (the extension's own, or the one it set for a tab).
        address: String,
        /// The page in front, whose window the panel's "current window" is, and the panel page's
        /// own browser id once the engine was told of it.
        owner: Cell<Option<i32>>,
        attached: Cell<Option<(i32, i32)>>,
        /// Where the panel was put last, in the window's points from its top left, and on the
        /// screen.
        placed: Cell<Option<Viewport>>,
        screen: Cell<Option<NSRect>>,
        /// The page has loaded once; it is in full view; it began to fade in then.
        loaded: Rc<Cell<bool>>,
        revealed: Cell<bool>,
        fading: Cell<Option<Instant>>,
    }

    impl ExtensionPanel {
        /// Opens the panel page at `address` for `extension`, in the storage of `context`, over
        /// `bounds` of Sid's window (or out of sight until it is placed). `owner` is the page in
        /// front, where the engine can be told.
        pub(crate) fn open(
            parent: WindowHandle<'_>,
            extension: &str,
            address: &str,
            context: &mut RequestContext,
            owner: Option<i32>,
        ) -> io::Result<Self> {
            let host = host_window(parent)
                .ok_or_else(|| io::Error::other("Sid's window is not an AppKit window."))?;
            let loaded = Rc::new(Cell::new(false));
            let mut client = PanelClient::new(loaded.clone());
            let settings = BrowserSettings {
                background_color: 0xff_ff_ff_ff,
                ..Default::default()
            };
            let window = ChromeWindow::create(
                &mut client,
                address,
                &settings,
                context,
                crate::popups::PopupLink::default(),
            )?;
            Ok(Self {
                window,
                host,
                extension: extension.to_owned(),
                address: address.to_owned(),
                owner: Cell::new(owner),
                attached: Cell::new(None),
                placed: Cell::new(None),
                screen: Cell::new(None),
                loaded,
                revealed: Cell::new(false),
                fading: Cell::new(None),
            })
        }

        /// The extension whose panel this is.
        pub(crate) fn extension(&self) -> &str {
            &self.extension
        }

        /// The page it opened with.
        pub(crate) fn address(&self) -> &str {
            &self.address
        }

        /// Whether the panel has come into full view over its column.
        pub(crate) fn revealed(&self) -> bool {
            self.revealed.get()
        }

        /// Puts the panel over `bounds` of Sid's window, or takes it out of sight (none: the
        /// column is not drawn now, or is still opening). It is out of sight and deaf to the
        /// mouse until it fades in (`tick`).
        pub(crate) fn place(&self, bounds: Option<Viewport>) {
            if self.placed.get() == bounds {
                return;
            }
            let Some(bounds) = bounds else {
                self.park();
                return;
            };
            // SAFETY: Sid's window is live while the panel is (the engine closes the panel with
            // the window) and this runs on the AppKit thread.
            unsafe {
                let content: id = msg_send![self.host, contentView];
                if content.is_null() {
                    return;
                }
                let area: NSRect = msg_send![content, bounds];
                // AppKit measures from the bottom left.
                let in_window = NSRect::new(
                    NSPoint::new(
                        f64::from(bounds.x),
                        area.size.height - f64::from(bounds.y) - f64::from(bounds.height),
                    ),
                    NSSize::new(f64::from(bounds.width), f64::from(bounds.height)),
                );
                let screen: NSRect = msg_send![self.host, convertRectToScreen: in_window];
                let whole = NSRect::new(
                    NSPoint::new(screen.origin.x.round(), screen.origin.y.round()),
                    NSSize::new(screen.size.width.round(), screen.size.height.round()),
                );
                // Out of sight until it fades in: also kept from taking the keyboard.
                self.window.place(self.host, whole, !self.revealed.get());
                self.screen.set(Some(whole));
            }
            self.placed.set(Some(bounds));
        }

        /// Takes the panel out of sight, keeping its page: it fades in again when it is put back.
        pub(crate) fn park(&self) {
            self.window.hide();
            self.placed.set(None);
            self.screen.set(None);
            self.revealed.set(false);
            self.fading.set(None);
        }

        /// Fades the placed panel in once its page has loaded and had a moment to draw itself.
        fn reveal(&self) {
            let Some(screen) = self.screen.get() else {
                return;
            };
            if self.revealed.get() || !self.loaded.get() {
                return;
            }
            let began = *self.fading.get().get_or_insert_with(Instant::now);
            self.fading.set(Some(began));
            let shown = began.elapsed().saturating_sub(SETTLE);
            let part = shown.as_secs_f64() / FADE.as_secs_f64();
            if part >= 1.0 {
                self.revealed.set(true);
                // Whole, and the mouse reaches it.
                self.window.place(self.host, screen, false);
            } else {
                // Eased out, as Chrome's side panel comes in.
                let eased = 1.0 - (1.0 - part).powi(3);
                self.window.set_opacity(eased);
            }
        }

        /// The page in front changed: the panel's "current window" is its window from now on.
        pub(crate) fn set_owner(&self, owner: Option<i32>) {
            self.owner.set(owner);
        }

        /// Keeps the engine told whose panel it is, and says whether the panel is still open: its
        /// page may close it (`window.close()`).
        pub(crate) fn tick(&self) -> bool {
            if self.window.shared().gone() {
                return false;
            }
            self.reveal();
            let Some(browser) = self.window.shared().browser() else {
                return true;
            };
            let panel = browser.identifier();
            match (self.owner.get(), self.attached.get()) {
                (Some(owner), attached) if attached != Some((panel, owner)) => {
                    if crate::sid_engine::actions::attach_popup(panel, owner) {
                        self.attached.set(Some((panel, owner)));
                    }
                }
                (None, Some((panel, _))) => {
                    crate::sid_engine::actions::detach_popup(panel);
                    self.attached.set(None);
                }
                _ => {}
            }
            true
        }

        pub(crate) fn close(&self) {
            if let Some((panel, _)) = self.attached.take() {
                crate::sid_engine::actions::detach_popup(panel);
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
