//! Linux sharing. Not built yet: Share Page reports that sharing is unavailable.

use std::io;

use gpui::Window;

pub(super) fn show(_window: &Window, _address: &str) -> io::Result<()> {
    Err(io::Error::other("Sharing is not available on Linux yet."))
}
