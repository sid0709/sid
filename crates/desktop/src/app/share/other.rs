//! Sharing on platforms Sid does not ship on. Share Page reports that it is unavailable.

use std::io;

use gpui::{App, Window};

pub(super) fn show(
    _window: &mut Window,
    _title: &str,
    _address: &str,
    _cx: &mut App,
) -> io::Result<()> {
    Err(io::Error::other(
        "Sharing is not available on this platform.",
    ))
}
