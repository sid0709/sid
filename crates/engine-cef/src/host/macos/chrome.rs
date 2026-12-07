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
    io,
    ptr::null_mut,
    rc::Rc,
};

use cef::*;
use cocoa::{
    base::{BOOL, NO, YES, id, nil},
    foundation::{NSPoint, NSRect, NSSize},
};
use objc::{class, msg_send, sel, sel_impl};

use crate::{OverlayRect, Viewport, popups::PopupLink};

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
            _is_devtools: i32,
        ) -> Option<BrowserViewDelegate> {
            let shared = Rc::new(Shared::default());
            self.popups.note_popup_shared(shared.clone());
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
    pub(super) fn native(&self) -> id {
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
            let _: () = msg_send![native, setAlphaValue: if parked { 0.0f64 } else { 1.0 }];
            let _: () = msg_send![native, setIgnoresMouseEvents: if parked { YES } else { NO }];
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
            }
            if shows && host_had_key == YES && !parked {
                // The person is working in Sid's window: the page takes the keyboard, as the
                // page of a tab does.
                self.window.activate();
                self.view.request_focus();
            }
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

    /// Takes the window off the screen, keeping the page.
    pub(crate) fn hide(&self) {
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

    /// Cuts the window open where something of Sid's is drawn over the page (a menu, a bar).
    /// The hole is in the window's layer, which needs a window that is not opaque; clicks in it
    /// fall through to Sid's window below. `viewport` is where the page is, in Sid's window.
    pub(crate) fn set_cutout(&self, viewport: Viewport, overlay: Option<OverlayRect>) {
        let hole = overlay.map(|rect| (hole_in(viewport, rect), f64::from(rect.radius)));
        if self
            .cutout
            .get()
            .map(|(rect, radius)| (as_tuple(rect), radius))
            == hole.map(|(rect, radius)| (as_tuple(rect), radius))
        {
            return;
        }
        let native = self.native();
        if native.is_null() {
            return;
        }
        self.cutout.set(hole);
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
            let Some((hole, radius)) = hole else {
                let _: () = msg_send![layer, setMask: nil];
                // Opaque again: the window server then does not blend the page with Sid's window.
                let _: () = msg_send![native, setOpaque: YES];
                return;
            };
            let clear: id = msg_send![class!(NSColor), clearColor];
            let _: () = msg_send![native, setOpaque: NO];
            let _: () = msg_send![native, setBackgroundColor: clear];
            let bounds: NSRect = msg_send![content, bounds];
            let path = CGPathCreateMutable();
            if path.is_null() {
                return;
            }
            CGPathAddRect(path, null_mut(), bounds);
            CGPathAddRoundedRect(path, null_mut(), hole, radius, radius);
            let mask: id = msg_send![class!(CAShapeLayer), layer];
            let rule: id = msg_send![class!(NSString), stringWithUTF8String: c"even-odd".as_ptr()];
            let _: () = msg_send![mask, setFrame: bounds];
            let _: () = msg_send![mask, setFillRule: rule];
            let _: () = msg_send![mask, setPath: path];
            let _: () = msg_send![layer, setMask: mask];
            CGPathRelease(path);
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

#[link(name = "CoreGraphics", kind = "framework")]
unsafe extern "C" {
    fn CGPathCreateMutable() -> *mut std::ffi::c_void;
    fn CGPathAddRect(path: *mut std::ffi::c_void, transform: *const std::ffi::c_void, rect: NSRect);
    fn CGPathAddRoundedRect(
        path: *mut std::ffi::c_void,
        transform: *const std::ffi::c_void,
        rect: NSRect,
        corner_width: f64,
        corner_height: f64,
    );
    fn CGPathRelease(path: *mut std::ffi::c_void);
}

/// The rectangle with its edges on whole points, so that the page is not blurred by half a
/// point.
fn on_whole_points(rect: NSRect) -> NSRect {
    let x = rect.origin.x.round();
    let y = rect.origin.y.round();
    NSRect::new(
        NSPoint::new(x, y),
        NSSize::new(
            (rect.origin.x + rect.size.width).round() - x,
            (rect.origin.y + rect.size.height).round() - y,
        ),
    )
}

fn as_tuple(rect: NSRect) -> (f64, f64, f64, f64) {
    (
        rect.origin.x,
        rect.origin.y,
        rect.size.width,
        rect.size.height,
    )
}

fn same_rect(left: NSRect, right: NSRect) -> bool {
    as_tuple(left) == as_tuple(right)
}

/// Where the overlay is inside the page's window, which AppKit draws from the bottom left, as
/// the layer of the window's content sees it.
fn hole_in(viewport: Viewport, overlay: OverlayRect) -> NSRect {
    NSRect::new(
        NSPoint::new(
            f64::from(overlay.x - viewport.x),
            f64::from(viewport.height - (overlay.y - viewport.y) - overlay.height),
        ),
        NSSize::new(f64::from(overlay.width), f64::from(overlay.height)),
    )
}

/// A page parked outside Sid's window: a background page that loads without being seen.
pub(crate) fn is_parked(viewport: Viewport) -> bool {
    viewport.x + viewport.width <= 0
}

#[cfg(test)]
mod tests {
    use super::*;

    fn rect(x: f64, y: f64, width: f64, height: f64) -> NSRect {
        NSRect::new(NSPoint::new(x, y), NSSize::new(width, height))
    }

    #[test]
    fn a_rectangle_keeps_whole_points_at_its_edges() {
        let rounded = on_whole_points(rect(10.4, 20.6, 100.3, 50.2));
        // The left edge 10.4 and the right edge 110.7 round to 10 and 111.
        assert_eq!(as_tuple(rounded), (10.0, 21.0, 101.0, 50.0));
        // Both edges are rounded, not the size, so neighbours still meet.
        let right = on_whole_points(rect(110.7, 20.6, 40.0, 50.2));
        assert_eq!(as_tuple(right), (111.0, 21.0, 40.0, 50.0));
    }

    #[test]
    fn the_hole_is_measured_from_the_pages_bottom_left() {
        let viewport = Viewport {
            x: 0,
            y: 100,
            width: 800,
            height: 600,
            scale: 2.0,
        };
        let overlay = OverlayRect {
            x: 700,
            y: 120,
            width: 90,
            height: 40,
            radius: 8,
        };
        let hole = hole_in(viewport, overlay);
        assert_eq!(as_tuple(hole), (700.0, 540.0, 90.0, 40.0));
    }

    #[test]
    fn only_a_page_wholly_left_of_the_window_is_parked() {
        let at = |x| Viewport {
            x,
            y: 0,
            width: 800,
            height: 600,
            scale: 1.0,
        };
        assert!(is_parked(at(-801)));
        assert!(is_parked(at(-800)));
        assert!(!is_parked(at(-799)));
        assert!(!is_parked(at(0)));
        assert!(!is_parked(at(240)));
    }
}
