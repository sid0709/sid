//! The popup on Windows: the extension's page in a child window of Sid's window, over its pages,
//! under the button that was pressed (`host/windows/child.rs`). As Chrome's, it closes when Escape
//! is pressed, when its page closes it, and when the keyboard goes back to the window or to
//! another application.

use std::{
    cell::Cell,
    io,
    rc::Rc,
    time::{Duration, Instant},
};

use cef::*;
use platform_windows::region::Rounded;
use raw_window_handle::WindowHandle;

use super::page::{PopupClient, State, auto_resize};
use super::{DEFAULT_SIZE, clamp_size, popup_origin};
use crate::host::windows::child::{ChildPage, Corners, Place, pointer_down};

/// How round the popup's corners are.
const CORNER: f64 = 8.0;
/// How long the popup is given to take the keyboard before losing it closes it.
const GRACE: Duration = Duration::from_millis(300);

/// An extension's popup, open under its button.
pub(crate) struct ExtensionPopup {
    page: ChildPage,
    state: Rc<State>,
    anchor: (f64, f64),
    /// When it was opened, or given the keyboard again.
    since: Cell<Instant>,
    /// It has had the keyboard: only then does losing it close the popup.
    had_keyboard: Cell<bool>,
    /// A dialog of its page has the keyboard.
    in_dialog: Cell<bool>,
    /// The left button was held at the last tick, and went down outside the popup.
    held: Cell<bool>,
    pressed_outside: Cell<bool>,
    /// The page this popup belongs to (`CefBrowser::GetIdentifier`), when Sid's own engine can
    /// be told: its "current window" is that page's window (`sid_engine.h`).
    owner: Option<i32>,
    /// The popup page's own browser id once the engine was told of it.
    attached: Cell<Option<i32>>,
    /// Chromium was asked to size the page to what it holds.
    sizing: Cell<bool>,
}

impl ExtensionPopup {
    /// Opens the popup page at `address` under `anchor` (a point of Sid's window, in points from
    /// its top left), in the storage of `context`. `owner` is the page the popup belongs to,
    /// where the engine can be told.
    pub(crate) fn open(
        parent: WindowHandle<'_>,
        anchor: (i32, i32),
        address: &str,
        context: &mut RequestContext,
        owner: Option<i32>,
    ) -> io::Result<Self> {
        let state = Rc::new(State {
            size: Cell::new(DEFAULT_SIZE),
            auto: Cell::new(false),
            escape: Cell::new(false),
        });
        let mut client = PopupClient::new(state.clone());
        let page = ChildPage::create(parent, &mut client, address, context)?;
        let popup = Self {
            page,
            state,
            anchor: (f64::from(anchor.0), f64::from(anchor.1)),
            since: Cell::new(Instant::now()),
            had_keyboard: Cell::new(false),
            in_dialog: Cell::new(false),
            held: Cell::new(false),
            pressed_outside: Cell::new(false),
            owner,
            attached: Cell::new(None),
            sizing: Cell::new(false),
        };
        popup.place();
        popup.page.focus();
        // Before the page's script runs, which may ask for the tab under it at once.
        popup.attach_to_owner();
        Ok(popup)
    }

    /// Puts the page under the button at the size it asked for.
    fn place(&self) {
        let size = self.state.size.get();
        let (width, height) = clamp_size(size.0, size.1);
        let (x, y) = popup_origin(self.page.room(), self.anchor, (width, height));
        let edges = self.page.edges(Place {
            x,
            y,
            width,
            height,
        });
        self.page.show_at(edges, Corners::All(CORNER));
    }

    /// The form the popup is seen in, in the pixels of Sid's window.
    pub(crate) fn form(&self) -> Option<Rounded> {
        self.page.form()
    }

    /// Keeps the popup in step with what its page said, and says whether it is still open.
    pub(crate) fn tick(&self) -> bool {
        if self.page.gone() || self.state.escape.get() {
            return false;
        }
        self.attach_to_owner();
        self.size_to_page();
        self.place();
        self.stays_open()
    }

    /// False once the window was pressed outside the popup, or the keyboard has gone back to it
    /// or to another application.
    fn stays_open(&self) -> bool {
        // A press closes the popup once it is a click, so that the popup's own button closes it
        // rather than opening it again. The title bar's presses move no keyboard.
        if pointer_down() {
            if !self.held.replace(true) {
                self.pressed_outside.set(self.page.pointer_outside());
            }
            return true;
        }
        self.held.set(false);
        if self.pressed_outside.replace(false) {
            return false;
        }
        if self.page.has_keyboard() {
            self.had_keyboard.set(true);
            self.in_dialog.set(false);
            return true;
        }
        if self.page.dialog_has_keyboard() {
            self.in_dialog.set(true);
            return true;
        }
        // One window is giving way to another while none is in front.
        if self.page.nothing_in_front() {
            return true;
        }
        if self.in_dialog.replace(false) && self.page.sid_in_front() {
            // The dialog closed, and Windows gave the keyboard to Sid's window.
            self.since.set(Instant::now());
            self.page.focus();
            return true;
        }
        let settling = self.since.get().elapsed() < GRACE;
        if settling && !self.had_keyboard.get() {
            self.page.focus();
        }
        settling || !self.had_keyboard.get()
    }

    /// Asks Chromium, once the popup's page has its browser, to size it to what it holds.
    fn size_to_page(&self) {
        if self.sizing.get() {
            return;
        }
        if let Some(host) = self.page.browser().host() {
            auto_resize(&host);
            self.sizing.set(true);
        }
    }

    /// Tells Sid's own engine whose popup this is, so that the extension's
    /// `chrome.tabs.query({currentWindow: true})` finds the page and not the popup.
    fn attach_to_owner(&self) {
        let Some(owner) = self.owner else { return };
        if self.attached.get().is_some() {
            return;
        }
        let id = self.page.browser().identifier();
        if crate::sid_engine::actions::attach_popup(id, owner) {
            self.attached.set(Some(id));
        }
    }

    pub(crate) fn close(&self) {
        if let Some(id) = self.attached.take() {
            crate::sid_engine::actions::detach_popup(id);
        }
        self.page.close();
    }
}
