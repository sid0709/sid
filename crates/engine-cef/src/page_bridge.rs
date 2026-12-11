//! A narrow channel from web pages to the browser for what the system shows on their behalf:
//! notifications a site may show, whether it is playing media, and the sign-ins it sends, which
//! the browser offers to save; and for what the person's own mouse did on the page: gestures, and
//! links held to preview them.
//!
//! The renderer gives each web page's main frame a bridge function before the page's own
//! scripts run. Reports arrive here on the browser's main thread and wait, keyed by Chromium's
//! browser ID, until the window that holds the page takes them. Tab IDs are not unique across
//! windows, so they cannot key this queue.

mod event;
mod queue;

use std::time::Duration;

const MESSAGE: &str = "sid-page-bridge";
/// Reports longer than this are dropped in the renderer, before they cross processes.
const MAX_PAYLOAD: usize = 4096;
/// Unclaimed reports a page may queue.
const MAX_PENDING: usize = 64;
/// The shortest gap between two notifications from one page.
const NOTIFICATION_INTERVAL: Duration = Duration::from_millis(500);
/// Reports no window claimed in this time belong to pages that have gone.
const STALE: Duration = Duration::from_secs(10);
const MAX_TITLE: usize = 256;
const MAX_BODY: usize = 1024;
const MAX_USER: usize = 256;
const MAX_PASSWORD: usize = 512;
/// The points of a gesture's path a report keeps.
const MAX_GESTURE_POINTS: usize = 128;
/// The longest link address a preview report keeps.
const MAX_ADDRESS: usize = 2048;

pub use event::{FillField, PageEvent};
pub(crate) use queue::{receive, take};

pub(crate) use renderer::install;

/// The renderer process's handler on the systems where Developer Tools are not embedded (Linux;
/// macOS and Windows use the one in `inspector`, which installs the bridge as well): it only gives
/// each web page's main frame the bridge. It is compiled everywhere, so that a macOS or Windows
/// build checks it too.
mod bridge_renderer;

#[cfg(not(any(target_os = "macos", target_os = "windows")))]
pub(crate) use bridge_renderer::render_handler;

/// The renderer side: the bridge function and the script that wraps the page's APIs.
mod renderer;

#[cfg(test)]
mod tests;
