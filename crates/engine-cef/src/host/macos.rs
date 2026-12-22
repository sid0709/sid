#![allow(unexpected_cfgs)]

mod application;
pub(crate) mod capture;
mod card;
pub(crate) mod chrome;
mod download_drag;
mod inspector;
pub(crate) mod lost_windows;
pub(crate) mod native_menus;
mod occlusion;
mod overlay;
pub(crate) mod stray;
mod termination;

use std::io;

use cef::{BrowserHost, ImplBrowserHost, WindowInfo};
use cocoa::{
    base::{NO, YES, id},
    foundation::{NSPoint, NSRect, NSSize},
};
use objc::{class, msg_send, sel, sel_impl};
use raw_window_handle::{RawWindowHandle, WindowHandle};

use super::{Notch, OverlayRect, Viewport};

pub(crate) use application::{install_application_methods, load_framework};
pub(crate) use inspector::InspectorHost;
pub(crate) use occlusion::stop_occlusion_checker;
pub(crate) use termination::{allow_quit, arm_quit, install_quit_handler, quit_requested};

/// The name of an AppKit object's class, for the diagnostics log.
///
/// # Safety
/// `object` is null or a live object, used on the AppKit thread.
unsafe fn class_of(object: id) -> String {
    if object.is_null() {
        return "none".to_owned();
    }
    // SAFETY: The caller gives a live object; `class` answers a live class.
    unsafe {
        let class: *const objc::runtime::Class = msg_send![object, class];
        if class.is_null() {
            "?".to_owned()
        } else {
            (*class).name().to_owned()
        }
    }
}

pub(crate) struct PageHost {
    container: id,
    viewport: Viewport,
    overlay: Option<OverlayRect>,
    /// The corner the page gives up, when it gives one.
    notch: Option<Notch>,
    /// A card of Sid's that stays over the page (`set_card`).
    card: Option<OverlayRect>,
    /// The page's window when it is of Chrome style: kept over the container, which stays
    /// hidden and measures where the page is.
    chrome: Option<chrome::ChromeWindow>,
}

/// Starts the drag of the file at `path` from the window whose view `parent` is, as a finished
/// download is dragged out of the list Settings draws itself. False when the left button is not
/// down or the application is not the active one.
pub(crate) fn begin_file_drag(parent: WindowHandle<'_>, path: &std::path::Path) -> bool {
    let RawWindowHandle::AppKit(parent) = parent.as_raw() else {
        return false;
    };
    let view: id = parent.ns_view.as_ptr().cast();
    download_drag::begin(view, path)
}

impl PageHost {
    pub(crate) fn new(parent: WindowHandle<'_>, viewport: Viewport) -> io::Result<Self> {
        let RawWindowHandle::AppKit(parent) = parent.as_raw() else {
            return Err(io::Error::other("CEF requires an AppKit view"));
        };
        let parent = parent.ns_view.as_ptr().cast();
        // SAFETY: GPUI supplies an AppKit view on the UI thread. The container keeps its own retain.
        unsafe {
            let container: id = msg_send![overlay::view_class(), alloc];
            let container: id = msg_send![container, initWithFrame: frame(parent, viewport)];
            if container.is_null() {
                return Err(io::Error::other(
                    "AppKit could not create the page viewport",
                ));
            }
            let _: () = msg_send![container, setAutoresizingMask: 0usize];
            let _: () = msg_send![container, setWantsLayer: YES];
            let layer: id = msg_send![container, layer];
            let _: () = msg_send![layer, setCornerRadius: 16.0f64];
            let _: () = msg_send![layer, setMasksToBounds: YES];
            let _: () = msg_send![container, setHidden: YES];
            let _: () = msg_send![parent, addSubview: container];
            Ok(Self {
                container,
                viewport,
                overlay: None,
                notch: None,
                card: None,
                chrome: None,
            })
        }
    }

    /// Makes this page one of Chrome style (`chrome`): a window of Views over the container.
    /// The page's browser follows (`chrome_browser`).
    pub(crate) fn start_chrome(
        &mut self,
        client: &mut cef::Client,
        address: &str,
        settings: &cef::BrowserSettings,
        context: &mut cef::RequestContext,
        popups: crate::popups::PopupLink,
    ) -> io::Result<()> {
        self.chrome = Some(chrome::ChromeWindow::create(
            client, address, settings, context, popups,
        )?);
        Ok(())
    }

    /// A page of Chrome style that another page opened (a popup, which keeps its opener): its
    /// window is made already and goes over a container of its own now.
    pub(crate) fn adopt_chrome(
        parent: WindowHandle<'_>,
        viewport: Viewport,
        window: chrome::ChromeWindow,
    ) -> io::Result<Self> {
        let mut page = Self::new(parent, viewport)?;
        page.chrome = Some(window);
        Ok(page)
    }

    /// What the page's Views delegates told, when the page is of Chrome style.
    pub(crate) fn chrome_shared(&self) -> Option<std::rc::Rc<chrome::Shared>> {
        self.chrome.as_ref().map(|chrome| chrome.shared().clone())
    }

    /// Puts the Chrome page's window where the container is, or takes it off.
    fn sync_chrome(&self) {
        if let Some(chrome) = &self.chrome {
            chrome.sync(self.container, chrome::is_parked(self.viewport));
        }
    }

    /// What the keyboard belongs to, for the diagnostics log: which window is the key window
    /// (Sid's own, this page's, or another), whether the application is active, and the key
    /// window's first responder. A keyboard that is not where the window thinks it is shows here.
    pub(crate) fn keyboard_state(&self) -> String {
        // SAFETY: AppKit objects used on the UI thread; each is checked for null before use.
        unsafe {
            let app: id = msg_send![class!(NSApplication), sharedApplication];
            let active: cocoa::base::BOOL = msg_send![app, isActive];
            let key: id = msg_send![app, keyWindow];
            let host: id = msg_send![self.container, window];
            let who = if key.is_null() {
                "none"
            } else if key == host {
                "sid"
            } else if self
                .chrome
                .as_ref()
                .is_some_and(|chrome| chrome.native() == key)
            {
                "page"
            } else {
                "other"
            };
            let responder: id = if key.is_null() {
                std::ptr::null_mut()
            } else {
                msg_send![key, firstResponder]
            };
            format!(
                "key window={who}, app active={}, first responder={}",
                active == YES,
                class_of(responder)
            )
        }
    }

    /// The keyboard to the page, when its window is not Sid's.
    pub(crate) fn focus_page(&self) {
        if let Some(chrome) = &self.chrome {
            chrome.focus_page();
        }
    }

    /// Whether the page's own window is the key window. A page of Chrome style is a window over
    /// Sid's, which is not the key window while the person works in the page.
    pub(crate) fn has_keyboard(&self) -> bool {
        self.chrome.as_ref().is_some_and(|chrome| chrome.is_key())
    }

    /// A container for a page CEF made parked in the window (a popup), with the page's view
    /// moved into it.
    pub(crate) fn adopt(
        parent: WindowHandle<'_>,
        viewport: Viewport,
        host: &BrowserHost,
    ) -> io::Result<Self> {
        let child: id = host.window_handle().cast();
        if child.is_null() {
            return Err(io::Error::other("The popup's page has no view"));
        }
        let page = Self::new(parent, viewport)?;
        // SAFETY: CEF's live view and the new container belong to the AppKit thread. The view
        // is kept alive while it changes superview.
        unsafe {
            let _: id = msg_send![child, retain];
            let _: () = msg_send![child, removeFromSuperview];
            let _: () = msg_send![page.container, addSubview: child];
            let _: () = msg_send![child, release];
            let bounds: NSRect = msg_send![page.container, bounds];
            let _: () = msg_send![child, setFrame: bounds];
        }
        Ok(page)
    }

    pub(crate) fn reparent(
        &mut self,
        _host: &BrowserHost,
        parent: WindowHandle<'_>,
    ) -> io::Result<()> {
        let RawWindowHandle::AppKit(parent) = parent.as_raw() else {
            return Err(io::Error::other("CEF requires an AppKit view"));
        };
        // SAFETY: The container owns a retain, and both GPUI views belong to the AppKit thread.
        unsafe {
            let _: () = msg_send![self.container, removeFromSuperview];
            let parent: id = parent.ns_view.as_ptr().cast();
            let _: () = msg_send![parent, addSubview: self.container];
            let _: () = msg_send![self.container, setFrame: frame(parent, self.viewport)];
        }
        // The page's window follows its container to the new window when it is next placed.
        if let Some(chrome) = &self.chrome {
            chrome.hide();
        }
        Ok(())
    }

    pub(crate) fn window_info(&self) -> WindowInfo {
        let mut info =
            WindowInfo::default().set_as_child(self.container.cast(), &self.viewport.child_rect());
        info.runtime_style = cef::RuntimeStyle::ALLOY;
        info
    }

    pub(crate) fn set_visible(&self, _host: &BrowserHost, visible: bool) {
        if let Some(chrome) = &self.chrome {
            chrome.set_wanted(visible);
            self.sync_chrome();
            return;
        }
        // SAFETY: This is the retained AppKit container, used on the UI thread.
        unsafe {
            let _: () = msg_send![self.container, setHidden: if visible { NO } else { YES }];
        }
    }

    pub(crate) fn detach_for_close(&self, host: &BrowserHost) {
        if let Some(chrome) = &self.chrome {
            chrome.set_wanted(false);
            chrome.hide();
            return;
        }
        detach_view(host);
    }

    pub(crate) fn focus_chrome(&self) {
        // SAFETY: The retained container belongs to the GPUI window on the AppKit thread. Its
        // superview is the view GPUI draws in and takes its keys through.
        unsafe {
            let parent: id = msg_send![self.container, superview];
            if let Some(chrome) = &self.chrome {
                chrome.focus_host(parent);
                return;
            }
            let window: id = msg_send![parent, window];
            let _: cocoa::base::BOOL = msg_send![window, makeFirstResponder: parent];
        }
    }

    pub(crate) fn yield_parked_focus(&self) {
        if let Some(chrome) = &self.chrome
            && chrome.is_key()
        {
            // SAFETY: As in `focus_chrome`.
            let parent: id = unsafe { msg_send![self.container, superview] };
            chrome.focus_host(parent);
        }
    }

    pub(crate) fn resize(&mut self, viewport: Viewport) -> bool {
        if self.viewport == viewport {
            // Sid's window resized from its left or bottom edge moves the page on the screen
            // without moving it in the window.
            self.sync_chrome();
            return false;
        }
        self.viewport = viewport;
        // SAFETY: The container and its parent are live views during this UI-thread call.
        unsafe {
            let parent: id = msg_send![self.container, superview];
            let _: () = msg_send![self.container, setFrame: frame(parent, viewport)];
        }
        if self.overlay.is_some() || self.card.is_some() {
            overlay::apply(self.container, self.viewport, self.overlay, self.card);
        }
        if let Some(chrome) = &self.chrome {
            self.sync_chrome();
            chrome.set_cutout(self.viewport, self.overlay, self.notch, self.card);
        }
        true
    }
    pub(crate) fn set_overlay(&mut self, _host: &BrowserHost, rect: Option<OverlayRect>) {
        if self.overlay != rect {
            self.overlay = rect;
            self.cut();
        }
    }

    /// A card of Sid's stays over the page at `card`, or no longer does. The page is cut open
    /// there and shaded round it, and takes the mouse only while the pointer is not over the card.
    pub(crate) fn set_card(&mut self, card: Option<OverlayRect>) {
        if self.card != card {
            self.card = card;
            self.cut();
        }
    }

    /// Cuts the page where Sid draws over it.
    fn cut(&self) {
        overlay::apply(self.container, self.viewport, self.overlay, self.card);
        if let Some(chrome) = &self.chrome {
            chrome.set_cutout(self.viewport, self.overlay, self.notch, self.card);
        }
    }

    /// The page gives up its bottom right corner from `notch` (or no longer does).
    pub(crate) fn set_notch(&mut self, notch: Option<Notch>) {
        if self.notch != notch {
            self.notch = notch;
            if let Some(chrome) = &self.chrome {
                chrome.set_cutout(self.viewport, self.overlay, self.notch, self.card);
            }
        }
    }
}

/// Where CEF makes a popup's page until its tab takes it: in the window, outside its bounds.
pub(crate) fn parked_window_info(parent: RawWindowHandle) -> Option<WindowInfo> {
    let RawWindowHandle::AppKit(parent) = parent else {
        return None;
    };
    let parked = cef::Rect {
        x: -10_000,
        y: 0,
        width: 800,
        height: 600,
    };
    let mut info = WindowInfo::default().set_as_child(parent.ns_view.as_ptr().cast(), &parked);
    info.runtime_style = cef::RuntimeStyle::ALLOY;
    Some(info)
}

pub(crate) fn detach_view(host: &BrowserHost) {
    let child: id = host.window_handle().cast();
    if child.is_null() {
        return;
    }
    // SAFETY: CEF provides the live child view on the AppKit thread. Keep it alive
    // while removing the superview's ownership, which can trigger native callbacks.
    unsafe {
        let _: id = msg_send![child, retain];
        let _: () = msg_send![child, removeFromSuperview];
        let _: () = msg_send![child, release];
    }
}

impl Drop for PageHost {
    fn drop(&mut self) {
        // SAFETY: The container has one retain from allocation, balanced here on the UI thread.
        unsafe {
            let _: () = msg_send![self.container, removeFromSuperview];
            let _: () = msg_send![self.container, release];
        }
    }
}

unsafe fn frame(parent: id, viewport: Viewport) -> NSRect {
    // SAFETY: The caller provides the live parent NSView on the UI thread.
    let bounds: NSRect = unsafe { msg_send![parent, bounds] };
    NSRect::new(
        NSPoint::new(
            f64::from(viewport.x),
            bounds.size.height - f64::from(viewport.y + viewport.height),
        ),
        NSSize::new(
            f64::from(viewport.width.max(1)),
            f64::from(viewport.height.max(1)),
        ),
    )
}
