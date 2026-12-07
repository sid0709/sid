//! Whether Sid runs inside a sandbox that limits what it may do on the desktop.

use std::{env, ffi::OsStr, path::Path};

/// Whether Sid runs inside Flatpak: `FLATPAK_ID` is set, or `/.flatpak-info` exists.
pub fn is_flatpak() -> bool {
    detect(
        env::var_os("FLATPAK_ID").as_deref(),
        Path::new("/.flatpak-info").exists(),
    )
}

fn detect(flatpak_id: Option<&OsStr>, info_file: bool) -> bool {
    flatpak_id.is_some_and(|id| !id.is_empty()) || info_file
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_id_or_the_info_file_marks_flatpak() {
        assert!(!detect(None, false));
        assert!(!detect(Some(OsStr::new("")), false));
        assert!(detect(Some(OsStr::new("org.sid.browser")), false));
        assert!(detect(None, true));
    }
}
