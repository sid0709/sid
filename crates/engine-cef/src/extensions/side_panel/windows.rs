//! The side panel on Windows: the extension's page in a child window of Sid's window, over the
//! column kept for it (`host/windows/child.rs`). It stays out of sight until its page has loaded
//! and had a moment to draw; a child window is not faded in as the Mac's window is.

use std::{cell::Cell, io, rc::Rc, time::Instant};

use cef::*;
use raw_window_handle::WindowHandle;

use super::page::{PanelClient, SETTLE};
use crate::{
    Viewport,
    host::windows::child::{ChildPage, Place},
};

/// An extension's side panel, open beside the page.
pub(crate) struct ExtensionPanel {
    page: ChildPage,
    /// The extension whose panel it is.
    extension: String,
    /// The page it opened with (the extension's own, or the one it set for a tab).
    address: String,
    /// The page in front, whose window the panel's "current window" is, and the panel page's own
    /// browser id once the engine was told of it.
    owner: Cell<Option<i32>>,
    attached: Cell<Option<(i32, i32)>>,
    /// Where the panel's column is, in the window's points from its top left.
    placed: Cell<Option<Viewport>>,
    /// The page has loaded once, when that was seen, and whether it is in view.
    loaded: Rc<Cell<bool>>,
    seen_loaded: Cell<Option<Instant>>,
    revealed: Cell<bool>,
}

impl ExtensionPanel {
    /// Opens the panel page at `address` for `extension`, in the storage of `context`, out of
    /// sight until it is placed. `owner` is the page in front, where the engine can be told.
    pub(crate) fn open(
        parent: WindowHandle<'_>,
        extension: &str,
        address: &str,
        context: &mut RequestContext,
        owner: Option<i32>,
    ) -> io::Result<Self> {
        let loaded = Rc::new(Cell::new(false));
        let mut client = PanelClient::new(loaded.clone());
        let page = ChildPage::create(parent, &mut client, address, context)?;
        Ok(Self {
            page,
            extension: extension.to_owned(),
            address: address.to_owned(),
            owner: Cell::new(owner),
            attached: Cell::new(None),
            placed: Cell::new(None),
            loaded,
            seen_loaded: Cell::new(None),
            revealed: Cell::new(false),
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

    /// Whether the panel has come into view over its column.
    pub(crate) fn revealed(&self) -> bool {
        self.revealed.get()
    }

    /// Puts the panel over `bounds` of Sid's window, or takes it out of sight (none: the column is
    /// not drawn now, or is still opening).
    pub(crate) fn place(&self, bounds: Option<Viewport>) {
        if self.placed.get() == bounds {
            return;
        }
        let Some(bounds) = bounds else {
            self.park();
            return;
        };
        self.placed.set(Some(bounds));
        if self.revealed.get() {
            self.page.show_at(place(bounds), 0.0);
        } else {
            self.page.stand_at(place(bounds));
        }
    }

    /// Takes the panel out of sight, keeping its page: it comes in again when it is put back.
    pub(crate) fn park(&self) {
        self.page.hide();
        self.placed.set(None);
        self.seen_loaded.set(None);
        self.revealed.set(false);
    }

    /// Brings the placed panel in once its page has loaded and had a moment to draw itself.
    fn reveal(&self) {
        let Some(bounds) = self.placed.get() else {
            return;
        };
        if !self.revealed.get() {
            if self.page.has_keyboard() {
                // Out of sight, it takes no keys.
                self.page.hide();
            }
            if !self.loaded.get() {
                return;
            }
            let since = self.seen_loaded.get().unwrap_or_else(Instant::now);
            self.seen_loaded.set(Some(since));
            if since.elapsed() < SETTLE {
                return;
            }
            self.revealed.set(true);
        }
        // Asked each turn: it stays on top, and follows a change of the window's scale.
        self.page.show_at(place(bounds), 0.0);
    }

    /// The page in front changed: the panel's "current window" is its window from now on.
    pub(crate) fn set_owner(&self, owner: Option<i32>) {
        self.owner.set(owner);
    }

    /// Keeps the engine told whose panel it is, and says whether the panel is still open: its page
    /// may close it (`window.close()`).
    pub(crate) fn tick(&self) -> bool {
        if self.page.gone() {
            return false;
        }
        self.reveal();
        let panel = self.page.browser().identifier();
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
        self.page.close();
    }
}

fn place(bounds: Viewport) -> Place {
    Place {
        x: f64::from(bounds.x),
        y: f64::from(bounds.y),
        width: f64::from(bounds.width),
        height: f64::from(bounds.height),
    }
}
