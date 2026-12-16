//! What extensions ask of the window a page of theirs is in, beyond its toolbar: to open or close
//! their side panel (`chrome.sidePanel.open()`, `.close()`) and, from a keyboard shortcut, to
//! press their button (`crate::sid_engine::panels`). The engine keeps the panel requests for
//! the whole process and the keyboard handler finds the shortcuts; each window takes those of its
//! own pages on its tick.

use std::sync::{
    Mutex, PoisonError,
    atomic::{AtomicI32, Ordering},
};

use super::{Engine, TabId};
use crate::sid_engine::panels;

/// One thing an extension asked of a window.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum ExtensionRequest {
    /// Show its side panel at `path` (the page it set for that tab).
    OpenPanel { extension: String, path: String },
    /// Close its side panel.
    ClosePanel { extension: String },
    /// Its shortcut that presses its button was pressed: press it as a click would.
    PressButton { extension: String },
    /// It asked for this tab to be the one in front (`chrome.tabs.update` with `active`).
    ActivateTab { tab: TabId },
}

/// A request not taken yet: one for the window, or a page to bring to the front (named by its
/// tab once a window that has the page takes it).
#[derive(Clone)]
enum Waiting {
    Request(ExtensionRequest),
    Activate,
}

/// Requests not taken yet, by the browser id of the page they are for.
static WAITING: Mutex<Vec<(i32, Waiting)>> = Mutex::new(Vec::new());

/// The engine's panel request number last read.
static SEEN: AtomicI32 = AtomicI32::new(0);

fn waiting() -> std::sync::MutexGuard<'static, Vec<(i32, Waiting)>> {
    WAITING.lock().unwrap_or_else(PoisonError::into_inner)
}

/// Keeps a request for the window of the page `browser_id` (the keyboard handler's).
pub(crate) fn keep(browser_id: i32, request: ExtensionRequest) {
    waiting().push((browser_id, Waiting::Request(request)));
}

impl Engine {
    /// The requests for this window's pages, oldest first, taken off the list.
    pub fn take_extension_requests(&self) -> Vec<ExtensionRequest> {
        let serial = panels::serial();
        if SEEN.swap(serial, Ordering::AcqRel) != serial {
            let mut waiting = waiting();
            for request in panels::requests() {
                let kept = if request.activate {
                    Waiting::Activate
                } else if request.open {
                    Waiting::Request(ExtensionRequest::OpenPanel {
                        extension: request.extension,
                        path: request.path,
                    })
                } else {
                    Waiting::Request(ExtensionRequest::ClosePanel {
                        extension: request.extension,
                    })
                };
                waiting.push((request.browser_id, kept));
            }
        }
        let ours: Vec<i32> = self
            .pages
            .values()
            .filter(|page| !page.is_closed())
            .map(|page| page.browser_id())
            .collect();
        let mut waiting = waiting();
        let mut taken = Vec::new();
        waiting.retain(|(browser, request)| {
            if !ours.contains(browser) {
                return true;
            }
            // A tab to bring to the front is named by its page here, where the page is known.
            let request = match request {
                Waiting::Activate => match self
                    .pages
                    .iter()
                    .find(|(_, page)| !page.is_closed() && page.browser_id() == *browser)
                {
                    Some((tab, _)) => ExtensionRequest::ActivateTab { tab: *tab },
                    None => return false,
                },
                Waiting::Request(request) => request.clone(),
            };
            taken.push(request);
            false
        });
        // A request for a page that closed before any window took it goes nowhere.
        if waiting.len() > 64 {
            let excess = waiting.len() - 64;
            waiting.drain(..excess);
        }
        taken
    }

    /// The page of extension `id`'s side panel for the tab `tab`, as the extension set it for that
    /// tab (else its own); None on stock CEF or when it has none there.
    pub fn extension_panel_path(&self, tab: TabId, id: &str) -> Option<String> {
        let page = self.pages.get(&tab).filter(|page| !page.is_closed())?;
        panels::panel_path(page.browser_id(), id)
    }
}
