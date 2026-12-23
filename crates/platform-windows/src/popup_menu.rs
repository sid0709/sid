//! A menu of the system's at the pointer, for a window too small to draw one of its own (the
//! sloth's).

use crate::{Error, Result};

/// One row of a menu.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Item {
    Command {
        title: String,
        enabled: bool,
        checked: bool,
    },
    Separator,
    Submenu {
        title: String,
        items: Vec<Item>,
    },
}

/// Shows `items` at the pointer for `window` (an `HWND`), which it brings to the front so that a
/// press elsewhere closes the menu. Answers the command chosen, counting the commands in the order
/// they stand in, those of a submenu where it stands; None if the menu was closed without one. It
/// returns when the menu is gone, and runs the thread's messages until then.
pub fn show(window: isize, items: &[Item]) -> Result<Option<usize>> {
    if window == 0 {
        return Err(Error::invalid("There is no window to show a menu for."));
    }
    imp::show(window, items)
}

#[cfg(windows)]
mod imp {
    use windows::{
        Win32::{
            Foundation::{LPARAM, POINT, WPARAM},
            UI::WindowsAndMessaging::{
                AppendMenuW, CreatePopupMenu, DestroyMenu, GetCursorPos, GetForegroundWindow,
                HMENU, MF_CHECKED, MF_GRAYED, MF_POPUP, MF_SEPARATOR, MF_STRING, PostMessageW,
                SetForegroundWindow, TPM_RETURNCMD, TPM_RIGHTBUTTON, TrackPopupMenu, WM_NULL,
            },
        },
        core::PCWSTR,
    };

    use super::Item;
    use crate::{Result, native};

    /// The menu of `items`. `commands` counts the commands so far, whose ids are their places
    /// from 1.
    fn menu(items: &[Item], commands: &mut usize) -> Result<HMENU> {
        // SAFETY: the menu is new, and every title outlives the call that reads it.
        unsafe {
            let menu = CreatePopupMenu().map_err(|error| native::os("CreatePopupMenu", &error))?;
            for item in items {
                let added = match item {
                    Item::Command {
                        title,
                        enabled,
                        checked,
                    } => {
                        let mut flags = MF_STRING;
                        if !enabled {
                            flags |= MF_GRAYED;
                        }
                        if *checked {
                            flags |= MF_CHECKED;
                        }
                        *commands += 1;
                        let title = native::wide(title);
                        AppendMenuW(menu, flags, *commands, native::pcwstr(&title))
                    }
                    Item::Separator => AppendMenuW(menu, MF_SEPARATOR, 0, PCWSTR::null()),
                    Item::Submenu { title, items } => {
                        // The menu that holds it destroys it with itself.
                        let below = self::menu(items, commands)?;
                        let title = native::wide(title);
                        AppendMenuW(menu, MF_POPUP, below.0 as usize, native::pcwstr(&title))
                    }
                };
                if let Err(error) = added {
                    let _ = DestroyMenu(menu);
                    return Err(native::os("AppendMenuW", &error));
                }
            }
            Ok(menu)
        }
    }

    pub(super) fn show(window: isize, items: &[Item]) -> Result<Option<usize>> {
        let menu = menu(items, &mut 0)?;
        let window = native::hwnd(window);
        let mut point = POINT::default();
        // SAFETY: the calls write the POINT they are given, take any handle, and the menu made
        // above lives until it is destroyed here.
        let chosen = unsafe {
            let _ = GetCursorPos(&mut point);
            // The menu needs its window in front; what had the keys gets them back after it.
            let before = GetForegroundWindow();
            let _ = SetForegroundWindow(window);
            let chosen = TrackPopupMenu(
                menu,
                TPM_RIGHTBUTTON | TPM_RETURNCMD,
                point.x,
                point.y,
                None,
                window,
                None,
            );
            // Without this the next menu of the window may close as it opens.
            let _ = PostMessageW(Some(window), WM_NULL, WPARAM(0), LPARAM(0));
            let _ = DestroyMenu(menu);
            if !before.is_invalid() {
                let _ = SetForegroundWindow(before);
            }
            chosen
        };
        Ok(usize::try_from(chosen.0)
            .ok()
            .and_then(|id| id.checked_sub(1)))
    }
}

#[cfg(not(windows))]
mod imp {
    use super::Item;
    use crate::{Error, Result};

    pub(super) fn show(_: isize, _: &[Item]) -> Result<Option<usize>> {
        Err(Error::Unsupported)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn no_window_is_refused() {
        assert!(matches!(show(0, &[]), Err(Error::Invalid(_))));
    }
}
