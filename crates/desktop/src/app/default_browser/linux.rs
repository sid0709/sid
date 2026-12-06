//! Sid as the default web browser on Linux: `platform_linux` writes the desktop file and the icons
//! into the person's data folder and has `xdg-settings` and `xdg-mime` choose it. A deb, an rpm
//! or a Flatpak installs the same desktop file system-wide; this is for a tarball or an AppImage,
//! and it is what "Make Default" does everywhere. Inside Flatpak the sandbox cannot change the
//! host's defaults, and the error says to choose Sid in the desktop's settings.
#![cfg_attr(not(target_os = "linux"), allow(dead_code))]

use std::{env, io};

use platform_linux::default_browser::{self, IconFile};

/// The sizes the desktop file's icon is installed at; `assets/icon` has these.
const ICONS: [IconFile<'static>; 6] = [
    IconFile {
        size: 16,
        png: include_bytes!("../../../../../assets/icon/AppIcon-16.png"),
    },
    IconFile {
        size: 32,
        png: include_bytes!("../../../../../assets/icon/AppIcon-32.png"),
    },
    IconFile {
        size: 64,
        png: include_bytes!("../../../../../assets/icon/AppIcon-64.png"),
    },
    IconFile {
        size: 128,
        png: include_bytes!("../../../../../assets/icon/AppIcon-128.png"),
    },
    IconFile {
        size: 256,
        png: include_bytes!("../../../../../assets/icon/AppIcon-256.png"),
    },
    IconFile {
        size: 512,
        png: include_bytes!("../../../../../assets/icon/AppIcon-512.png"),
    },
];

/// Whether the desktop's default web browser is Sid. `None` when no tool can answer (no
/// `xdg-settings` and no `xdg-mime`, as inside Flatpak), so the window does not nag.
pub(crate) fn is_default() -> Option<bool> {
    default_browser::is_default().ok()
}

pub(crate) fn register() -> io::Result<()> {
    let exe = env::current_exe()?;
    default_browser::register(&exe, &ICONS).map_err(io::Error::from)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_icon_is_a_png_of_the_size_it_claims() {
        for icon in &ICONS {
            assert_eq!(&icon.png[..8], b"\x89PNG\r\n\x1a\n", "{}", icon.size);
            // The width and the height follow the signature and the IHDR chunk's header.
            let width = u32::from_be_bytes(icon.png[16..20].try_into().unwrap());
            let height = u32::from_be_bytes(icon.png[20..24].try_into().unwrap());
            assert_eq!((width, height), (icon.size, icon.size));
        }
    }
}
