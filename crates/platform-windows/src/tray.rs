//! A notification-area icon ("tray icon") with a menu, for keeping Sid running after its last
//! window closes.
//!
//! The icon lives on a thread of its own, with a hidden window that receives what the shell
//! reports about it. The window is a top-level one, never message-only: the shell broadcasts
//! `TaskbarCreated` (sent when Explorer starts again and the icon must be added again) to
//! top-level windows only. What the person does comes back as [`Event`]s on a channel, which the
//! owner polls from the thread that draws Sid's windows; nothing here touches those windows.

use std::sync::mpsc::Receiver;

use crate::{Error, Result};

/// The most entries a menu may have.
const MAX_ENTRIES: usize = 64;
/// The most characters a menu label may have.
const MAX_LABEL: usize = 256;
/// A tooltip holds 127 UTF-16 units and a terminating NUL.
const MAX_TOOLTIP_UNITS: usize = 127;
/// Menu command ids stay below this, as the value `TrackPopupMenu` answers is a signed integer.
const MAX_ID: u32 = 0x7fff_ffff;

/// The icon as RGBA pixels, row by row from the top, not premultiplied. Windows scales it to the
/// size the notification area needs, so give it at least 32 by 32.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Icon {
    pub width: u32,
    pub height: u32,
    pub rgba: Vec<u8>,
}

impl Icon {
    /// Checks that the pixels fit the size, which is from 1 to 256 on each side.
    pub fn validate(&self) -> Result<()> {
        let sides = 1..=256;
        if !sides.contains(&self.width) || !sides.contains(&self.height) {
            return Err(Error::invalid(
                "The tray icon must be 1 to 256 pixels each way.",
            ));
        }
        let expected = (self.width as usize)
            .checked_mul(self.height as usize)
            .and_then(|pixels| pixels.checked_mul(4));
        if expected != Some(self.rgba.len()) {
            return Err(Error::invalid(
                "The tray icon needs four bytes (red, green, blue, alpha) for every pixel.",
            ));
        }
        Ok(())
    }
}

/// One line of the menu.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Entry {
    /// A command. `id` is what [`Event::Menu`] reports; it is unique and not zero.
    Item {
        id: u32,
        label: String,
        enabled: bool,
    },
    Separator,
}

/// What the icon looks like and offers.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Config {
    /// The tooltip. Cut to 127 UTF-16 units.
    pub tooltip: String,
    pub icon: Icon,
    pub menu: Vec<Entry>,
}

impl Config {
    /// Checks the icon and the menu and cuts the tooltip, answering the configuration to use.
    pub fn validated(mut self) -> Result<Self> {
        self.icon.validate()?;
        if self.menu.len() > MAX_ENTRIES {
            return Err(Error::invalid("The tray menu has too many entries."));
        }
        let mut seen = Vec::new();
        for entry in &mut self.menu {
            if let Entry::Item { id, label, .. } = entry {
                if *id == 0 || *id > MAX_ID {
                    return Err(Error::invalid(
                        "A tray menu id must be from 1 to 2147483647.",
                    ));
                }
                if seen.contains(id) {
                    return Err(Error::invalid("Two tray menu entries have the same id."));
                }
                seen.push(*id);
                let text: String = label.trim().chars().take(MAX_LABEL).collect();
                if text.is_empty() || text.contains('\0') {
                    return Err(Error::invalid("A tray menu entry needs a label."));
                }
                *label = text;
            }
        }
        self.tooltip = String::from_utf16_lossy(&tooltip_units(&self.tooltip));
        Ok(self)
    }
}

/// What the person did with the icon.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Event {
    /// They clicked it (or pressed Enter or Space on it): bring Sid forward.
    Activate,
    /// They chose a menu entry; the value is its `id`.
    Menu(u32),
}

/// The icon in the notification area. It is removed when this is dropped.
pub struct Tray {
    events: Receiver<Event>,
    handle: imp::Handle,
}

impl Tray {
    /// Shows the icon. Fails when the configuration is not valid, or when Windows refuses the
    /// icon.
    pub fn new(config: Config) -> Result<Self> {
        let (events, handle) = imp::start(config.validated()?)?;
        Ok(Self { events, handle })
    }

    /// What the person has done since the last look; poll it from the thread of the windows.
    pub fn events(&self) -> &Receiver<Event> {
        &self.events
    }
}

impl Drop for Tray {
    fn drop(&mut self) {
        self.handle.close();
    }
}

/// The text of a tooltip as UTF-16, cut to the units the shell keeps, never in the middle of a
/// surrogate pair.
#[cfg_attr(not(windows), allow(dead_code))]
pub(crate) fn tooltip_units(text: &str) -> Vec<u16> {
    let mut units = Vec::new();
    let mut pair = [0_u16; 2];
    for character in text.chars() {
        let encoded = character.encode_utf16(&mut pair);
        if units.len() + encoded.len() > MAX_TOOLTIP_UNITS {
            break;
        }
        units.extend_from_slice(encoded);
    }
    units
}

/// RGBA as the premultiplied BGRA a 32-bit bitmap with an alpha channel holds.
#[cfg_attr(not(windows), allow(dead_code))]
pub(crate) fn premultiplied_bgra(rgba: &[u8]) -> Vec<u8> {
    let scale =
        |channel: u8, alpha: u8| ((u16::from(channel) * u16::from(alpha) + 127) / 255) as u8;
    rgba.as_chunks::<4>()
        .0
        .iter()
        .flat_map(|pixel| {
            let alpha = pixel[3];
            [
                scale(pixel[2], alpha),
                scale(pixel[1], alpha),
                scale(pixel[0], alpha),
                alpha,
            ]
        })
        .collect()
}

/// The all-zero monochrome mask an icon with an alpha channel carries: rows of 16-bit words.
#[cfg_attr(not(windows), allow(dead_code))]
pub(crate) fn mask_bits(width: u32, height: u32) -> Vec<u8> {
    vec![0; width.div_ceil(16) as usize * 2 * height as usize]
}

/// What the shell's report means for the icon.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[cfg_attr(not(windows), allow(dead_code))]
pub(crate) enum Action {
    Activate,
    /// Open the menu, at this point of the screen when the shell gave one.
    Menu(Option<(i32, i32)>),
}

// Notification codes of the shell and mouse messages, as numbers.
const WM_LBUTTONUP: u32 = 0x0202;
const WM_RBUTTONUP: u32 = 0x0205;
const WM_CONTEXTMENU: u32 = 0x007b;
const NIN_SELECT: u32 = 0x0400;
const NIN_KEYSELECT: u32 = 0x0401;

/// Reads the callback message of the icon. With version 4 of the notification protocol the event
/// is the low word of `lparam` and `wparam` holds the screen point of the icon; before it, `lparam`
/// is the mouse message.
#[cfg_attr(not(windows), allow(dead_code))]
pub(crate) fn decode(version4: bool, wparam: usize, lparam: isize) -> Option<Action> {
    if version4 {
        let code = (lparam as usize & 0xffff) as u32;
        let point = (
            i32::from((wparam & 0xffff) as u16 as i16),
            i32::from(((wparam >> 16) & 0xffff) as u16 as i16),
        );
        match code {
            NIN_SELECT | NIN_KEYSELECT => Some(Action::Activate),
            WM_CONTEXTMENU => Some(Action::Menu(Some(point))),
            _ => None,
        }
    } else {
        match lparam as u32 {
            WM_LBUTTONUP => Some(Action::Activate),
            WM_RBUTTONUP => Some(Action::Menu(None)),
            _ => None,
        }
    }
}

#[cfg(windows)]
mod imp;

#[cfg(not(windows))]
mod imp {
    use std::sync::mpsc::Receiver;

    use super::{Config, Event};
    use crate::{Error, Result};

    pub(super) struct Handle;

    impl Handle {
        pub(super) fn close(&mut self) {}
    }

    pub(super) fn start(_config: Config) -> Result<(Receiver<Event>, Handle)> {
        Err(Error::Unsupported)
    }
}

#[cfg(test)]
mod tests;
