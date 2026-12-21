//! The Views window of one page, and how it is kept over the page.

use std::{
    cell::Cell,
    io,
    rc::Rc,
    sync::atomic::{AtomicBool, Ordering},
};

use cef::*;
use cocoa::{
    base::{BOOL, NO, YES, id, nil},
    foundation::NSRect,
};
use objc::{class, msg_send, sel, sel_impl};

use crate::{Notch, OverlayRect, Viewport, popups::PopupLink};

use super::geometry::{as_tuple, hole_in, ignores_mouse, on_whole_points, same_rect};
use super::{
    ANIMATION_NONE, FULL_SCREEN_AUXILIARY, PageView, PageWindow, STYLE_BORDERLESS, STYLE_TITLED,
    Shared, WINDOW_ABOVE,
};
use super::{mask, notch};

/// Set while Sid is about to quit after ⌘Q was held: its windows are hidden until the keys come
/// up, and `place` would otherwise show a page again at its next call.
static ALL_HIDDEN: AtomicBool = AtomicBool::new(false);

/// Keeps every page window see-through, or lets them show again.
pub(crate) fn hide_all(hidden: bool) {
    ALL_HIDDEN.store(hidden, Ordering::Relaxed);
}

/// The Views window of one page, and how it is kept over the page.
pub(crate) struct ChromeWindow {
    window: Window,
    shared: Rc<Shared>,
    view: BrowserView,
    /// Whether the page is to be on the screen now (its tab is shown).
    wanted: Cell<bool>,
    /// Whether the window has been shown (`Window::show`) since it was made.
    shown: Cell<bool>,
    /// The frame came off and the window can take the keyboard.
    ready: Cell<bool>,
    /// The cutout now in the window's layer, so that it is made only once.
    cutout: Cell<Option<(NSRect, f64)>>,
    /// The corner the page gives up now (`set_cutout`).
    notch: Cell<Option<mask::Local>>,
    /// The card that stays over the page now, and the size of the page it was last cut in.
    card: Cell<Option<(NSRect, f64)>>,
    size: Cell<(i32, i32)>,
    /// The window as `notch::arm` has it while the page has a notch, else null.
    armed: Cell<id>,
    /// Whether the page was last put off the screen (`place`).
    parked: Cell<bool>,
}

impl ChromeWindow {
    /// Makes the window of a page, hidden. The page's browser follows a moment later
    /// (`Shared::browser`). Errors when Views cannot make the window, or when the window kept
    /// its frame: a page under a title bar is not a page of a tab.
    pub(crate) fn create(
        client: &mut Client,
        address: &str,
        settings: &BrowserSettings,
        context: &mut RequestContext,
        popups: PopupLink,
    ) -> io::Result<Self> {
        let shared = Rc::new(Shared::default());
        let mut delegate = PageView::new(shared.clone(), popups);
        let view = browser_view_create(
            Some(client),
            Some(&CefString::from(address)),
            Some(settings),
            None,
            Some(context),
            Some(&mut delegate),
        )
        .ok_or_else(|| io::Error::other("Chromium could not make a page of Chrome style."))?;
        Self::adopt(view, shared)
    }

    /// Makes the window of a page whose view CEF made: the popup of another page, or a page that
    /// `create` just made. The window is hidden and has no frame.
    pub(crate) fn adopt(view: BrowserView, shared: Rc<Shared>) -> io::Result<Self> {
        let mut window_delegate = PageWindow::new(view.clone(), shared.clone());
        let window = window_create_top_level(Some(&mut window_delegate))
            .ok_or_else(|| io::Error::other("Chromium could not make the page's window."))?;
        let chrome = Self {
            window,
            shared,
            view,
            wanted: Cell::new(false),
            shown: Cell::new(false),
            ready: Cell::new(false),
            cutout: Cell::new(None),
            notch: Cell::new(None),
            card: Cell::new(None),
            size: Cell::new((0, 0)),
            armed: Cell::new(nil),
            parked: Cell::new(true),
        };
        // The frame comes off first. A window that keeps it is closed empty, and no page has been
        // started in it.
        if !chrome.take_frame_off() {
            chrome.close();
            return Err(io::Error::other(
                "The page's window kept its frame, so it cannot be shown inside a tab.",
            ));
        }
        // The page's view goes in now, and its browser is made with it. The window stays off the
        // screen until Sid puts it over the page: shown now it would flash at Chromium's own size.
        chrome
            .window
            .add_child_view(Some(&mut View::from(&chrome.view)));
        chrome.window.hide();
        if let Some(browser) = chrome.view.browser() {
            chrome.shared.set_browser(Some(browser));
        }
        Ok(chrome)
    }

    pub(crate) fn shared(&self) -> &Rc<Shared> {
        &self.shared
    }

    /// The NSWindow behind the Views window. On a Mac CEF's window handle is the window's view.
    pub(in super::super) fn native(&self) -> id {
        let handle: id = self.window.window_handle().cast();
        if handle.is_null() {
            return nil;
        }
        // SAFETY: The handle is the live view or window CEF made, used on the AppKit thread.
        unsafe {
            let is_window: BOOL = msg_send![handle, isKindOfClass: class!(NSWindow)];
            if is_window == YES {
                handle
            } else {
                msg_send![handle, window]
            }
        }
    }

    /// Takes the frame off, once, before the window is first shown: a borderless window is its
    /// content and nothing else. False when the frame stays, or when the window cannot take the
    /// keyboard without it.
    fn take_frame_off(&self) -> bool {
        let window = self.native();
        if window.is_null() {
            return false;
        }
        // SAFETY: The window is live and this runs on the AppKit thread.
        unsafe {
            let _: () = msg_send![window, setStyleMask: STYLE_BORDERLESS];
            let _: () = msg_send![window, setMovable: NO];
            let _: () = msg_send![window, setHasShadow: NO];
            let _: () = msg_send![window, setAnimationBehavior: ANIMATION_NONE];
            let behavior: usize = msg_send![window, collectionBehavior];
            let _: () = msg_send![window, setCollectionBehavior: behavior | FULL_SCREEN_AUXILIARY];
            let mask: usize = msg_send![window, styleMask];
            let takes_keys: BOOL = msg_send![window, canBecomeKeyWindow];
            self.ready
                .set(mask & STYLE_TITLED == 0 && takes_keys == YES);
        }
        self.ready.get()
    }

    /// Whether the page is to be on the screen.
    pub(crate) fn set_wanted(&self, wanted: bool) {
        self.wanted.set(wanted);
    }

    /// Puts the window over `container`'s rectangle, or takes it away when the page is not
    /// wanted or the container has no window. A page parked outside the window (`parked`: a
    /// background page that keeps loading) stays on the screen but cannot be seen or clicked.
    pub(crate) fn sync(&self, container: id, parked: bool) {
        if !self.ready.get() || self.shared.gone() {
            return;
        }
        // SAFETY: The container is Sid's live view and the window is CEF's; both belong to the
        // AppKit thread.
        unsafe {
            let host: id = if container.is_null() {
                nil
            } else {
                msg_send![container, window]
            };
            if !self.wanted.get() || host.is_null() || self.native().is_null() {
                self.hide();
                return;
            }
            let bounds: NSRect = msg_send![container, bounds];
            let in_window: NSRect = msg_send![container, convertRect: bounds toView: nil];
            let screen: NSRect = msg_send![host, convertRectToScreen: in_window];
            self.place(host, on_whole_points(screen), parked);
        }
    }

    /// Puts the window over `screen` (in screen points) as a child window of `host`, and shows it.
    pub(crate) fn place(&self, host: id, screen: NSRect, parked: bool) {
        let native = self.native();
        if !self.ready.get() || self.shared.gone() || host.is_null() || native.is_null() {
            return;
        }
        if screen.size.width < 1.0 || screen.size.height < 1.0 {
            self.hide();
            return;
        }
        // SAFETY: Sid's window and CEF's belong to the AppKit thread.
        unsafe {
            let frame: NSRect = msg_send![native, frameRectForContentRect: screen];
            let current: NSRect = msg_send![native, frame];
            if !same_rect(current, frame) {
                let _: () = msg_send![native, setFrame: frame display: YES];
            }
            let clear = parked || ALL_HIDDEN.load(Ordering::Relaxed);
            let _: () = msg_send![native, setAlphaValue: if clear { 0.0f64 } else { 1.0 }];
            self.parked.set(parked);
            self.pass_mouse(native);
            let host_had_key: BOOL = msg_send![host, isKeyWindow];
            let shows = !self.shown.get();
            if shows {
                self.window.show();
                self.shown.set(true);
            }
            let parent: id = msg_send![native, parentWindow];
            if parent != host {
                if !parent.is_null() {
                    let _: () = msg_send![parent, removeChildWindow: native];
                }
                let _: () = msg_send![host, addChildWindow: native ordered: WINDOW_ABOVE];
                log_attachment(native, host, "put over");
            }
            if shows && host_had_key == YES && !parked {
                // The person is working in Sid's window: the page takes the keyboard, as the
                // page of a tab does.
                self.window.activate();
                self.view.request_focus();
            }
        }
    }

    /// Fades the window, while it is shown: an extension's side panel comes in this way once its
    /// page has drawn itself (`extensions/side_panel.rs`). `place` sets it whole again.
    pub(crate) fn set_opacity(&self, alpha: f64) {
        let native = self.native();
        if !self.shown.get() || self.shared.gone() || native.is_null() {
            return;
        }
        // SAFETY: The window is CEF's and this runs on the AppKit thread.
        unsafe {
            let alpha = if ALL_HIDDEN.load(Ordering::Relaxed) {
                0.0
            } else {
                alpha.clamp(0.0, 1.0)
            };
            let _: () = msg_send![native, setAlphaValue: alpha];
        }
    }

    /// Whether the window has the keyboard.
    pub(crate) fn is_key(&self) -> bool {
        let native = self.native();
        if native.is_null() {
            return false;
        }
        // SAFETY: The window is CEF's, used on the AppKit thread.
        let key: BOOL = unsafe { msg_send![native, isKeyWindow] };
        key == YES
    }

    /// Stops watching the pointer over the page's notch, if it was watched.
    fn disarm(&self) {
        let armed = self.armed.replace(nil);
        if !armed.is_null() {
            notch::arm(armed, notch::Parts::default(), false);
        }
    }

    /// Takes the window off the screen, keeping the page.
    pub(crate) fn hide(&self) {
        self.disarm();
        if !self.shown.get() || self.shared.gone() {
            return;
        }
        self.shown.set(false);
        let native = self.native();
        if native.is_null() {
            return;
        }
        // SAFETY: The window is CEF's and this runs on the AppKit thread.
        unsafe {
            let parent: id = msg_send![native, parentWindow];
            let had_key: BOOL = msg_send![native, isKeyWindow];
            if !parent.is_null() {
                let _: () = msg_send![parent, removeChildWindow: native];
                log_attachment(native, parent, "taken off");
            }
            self.window.hide();
            if had_key == YES && !parent.is_null() {
                // The keyboard goes back to Sid's window, not to whatever window is next.
                let _: () = msg_send![parent, makeKeyWindow];
            }
        }
    }

    /// The keyboard to the page.
    pub(crate) fn focus_page(&self) {
        if self.shown.get() && !self.shared.gone() {
            self.window.activate();
            self.view.request_focus();
        }
    }

    /// The keyboard back to Sid's window, which the page left. `view` is the view GPUI draws in
    /// and takes its keys through (the page container's superview): it is a subview of the
    /// window's content view, which takes no key, so making the content view the first responder
    /// left Sid's inputs deaf (the find bar, the address bar after ⌘L; first run, 2026-12-07,
    /// `first responder=NSView` in the diagnostics log).
    pub(crate) fn focus_host(&self, view: id) {
        let native = self.native();
        if native.is_null() {
            return;
        }
        // SAFETY: The window is CEF's, its parent is Sid's and `view` is Sid's live view; all
        // belong to the AppKit thread.
        unsafe {
            let parent: id = msg_send![native, parentWindow];
            if parent.is_null() {
                return;
            }
            let _: () = msg_send![parent, makeKeyWindow];
            let target: id = if view.is_null() {
                msg_send![parent, contentView]
            } else {
                view
            };
            let _: BOOL = msg_send![parent, makeFirstResponder: target];
        }
    }

    /// Cuts the window open where something of Sid's is drawn over the page (a menu, a bar), where a
    /// card stays over it (`card`), and away where the page gives up a corner (`notch`: the chip of a
    /// split view's pane).
    /// The hole is in the window's layer, which needs a window that is not opaque; clicks in it
    /// fall through to Sid's window below. `viewport` is where the page is, in Sid's window.
    pub(crate) fn set_cutout(
        &self,
        viewport: Viewport,
        overlay: Option<OverlayRect>,
        notch: Option<Notch>,
        card: Option<OverlayRect>,
    ) {
        let hole = overlay.map(|rect| (hole_in(viewport, rect), f64::from(rect.radius)));
        let corner = notch.map(|notch| mask::Local::of(viewport, notch));
        let card = card.map(|rect| (hole_in(viewport, rect), f64::from(rect.radius)));
        let size = (viewport.width, viewport.height);
        let place = |part: Option<(NSRect, f64)>| {
            part.map(|(rect, radius)| (as_tuple(rect), radius))
        };
        // A card stands a set way in from the page's corner, so a page that only grew would leave
        // its cut as it was: the page's size is part of the shape.
        if place(self.cutout.get()) == place(hole)
            && place(self.card.get()) == place(card)
            && self.notch.get() == corner
            && (card.is_none() || self.size.get() == size)
        {
            return;
        }
        let native = self.native();
        if native.is_null() {
            return;
        }
        self.cutout.set(hole);
        self.notch.set(corner);
        self.card.set(card);
        self.size.set(size);
        // Clicks over the page go to what Sid draws there while it is there; over the notch and the
        // card, while the pointer is.
        self.pass_mouse(native);
        // SAFETY: The window and its layer are CEF's, used on the AppKit thread. The shape layer
        // retains the path, and the content layer retains the shape layer.
        unsafe {
            let content: id = msg_send![native, contentView];
            if content.is_null() {
                return;
            }
            let _: () = msg_send![content, setWantsLayer: YES];
            let layer: id = msg_send![content, layer];
            if layer.is_null() {
                return;
            }
            let open = mask::open_card(hole, card);
            super::super::card::shade(layer, open);
            if hole.is_none() && corner.is_none() && open.is_none() {
                mask::clear(layer);
                // Opaque again: the window server then does not blend the page with Sid's window.
                let _: () = msg_send![native, setOpaque: YES];
                return;
            }
            let clear: id = msg_send![class!(NSColor), clearColor];
            let _: () = msg_send![native, setOpaque: NO];
            let _: () = msg_send![native, setBackgroundColor: clear];
            let bounds: NSRect = msg_send![content, bounds];
            mask::apply(layer, bounds, hole, corner, card);
        }
    }

    /// Lets the mouse go by to Sid's window while the page is parked or has something of Sid's
    /// drawn over it (`ignores_mouse`), or while the pointer is over its notch or its card, and gives
    /// it to the page otherwise.
    fn pass_mouse(&self, native: id) {
        let base = ignores_mouse(self.parked.get(), self.cutout.get().is_some());
        let (_, height) = self.size.get();
        let parts = notch::Parts {
            corner: self.notch.get().map(|corner| (corner.left, corner.top)),
            card: self.card.get().map(|(rect, _)| {
                // From the window's top, where the cut is measured from its bottom.
                let top = f64::from(height) - rect.origin.y - rect.size.height;
                (rect.origin.x, top, rect.size.width, rect.size.height)
            }),
        };
        let ignores = notch::arm(native, parts, base);
        self.armed.set(if parts.any() { native } else { nil });
        // SAFETY: The window is CEF's, used on the AppKit thread.
        unsafe {
            let _: () = msg_send![native, setIgnoresMouseEvents: if ignores { YES } else { NO }];
        }
    }

    /// Ends the window: off the screen, then closed. The browser inside is closed by the page.
    pub(crate) fn close(&self) {
        self.hide();
        self.shown.set(false);
        if !self.shared.gone() && self.window.is_closed() == 0 {
            self.window.close();
        }
    }
}

impl Drop for ChromeWindow {
    fn drop(&mut self) {
        self.close();
    }
}

/// `page window 0x30ea put over window 0x2d6e`: which of Sid's windows a page's window is a child
/// of, for the log of the windows (`diagnostics/macos`). The numbers are as the window server's
/// own log writes them.
///
/// SAFETY: Both are live windows, on the AppKit thread.
unsafe fn log_attachment(page: id, window: id, how: &str) {
    // SAFETY: as the caller says.
    let (page, window): (isize, isize) = unsafe {
        (
            msg_send![page, windowNumber],
            msg_send![window, windowNumber],
        )
    };
    crate::diagnostics::line(
        "window",
        &format!("page window {page:#x} {how} window {window:#x}"),
    );
}
