//! Sharing on platforms Sid does not ship on. Share Page reports that it is unavailable.

use std::io;

use gpui::Window;

pub(super) fn show(_window: &Window, _address: &str) -> io::Result<()> {
    Err(io::Error::other(
        "Sharing is not available on this platform.",
    ))
}
