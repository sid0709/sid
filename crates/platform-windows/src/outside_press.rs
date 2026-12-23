//! Puts a menu drawn in a window of its own away when a button is pressed outside it. Such a
//! window never takes the focus, and a web page is a window inside the browser's, so no window is
//! deactivated by a press on the page: the thread's presses are watched instead.

use crate::{Error, Result};

/// Watches this thread's presses for as long as it lives: one anywhere but on the menu, or on its
/// owner's own client area (the app answers that one), sends the menu `WM_CLOSE`.
#[derive(Debug)]
pub struct OutsidePress {
    popup: isize,
}

/// Watches for presses outside the menu `popup`, which belongs to `owner` (both `HWND`s). Call it,
/// and drop what it answers, on the thread of the two windows.
pub fn watch(popup: isize, owner: isize) -> Result<OutsidePress> {
    if popup == 0 || owner == 0 {
        return Err(Error::invalid("There is no window to watch."));
    }
    imp::watch(popup, owner)?;
    Ok(OutsidePress { popup })
}

impl Drop for OutsidePress {
    fn drop(&mut self) {
        imp::unwatch(self.popup);
    }
}

/// Whether a press on `target` is outside the menu `popup` of `owner`. `frame` says that it is on
/// a window's frame (its caption buttons or its edges) and not in its client area.
#[cfg_attr(not(windows), allow(dead_code))]
fn outside(target: isize, frame: bool, popup: isize, owner: isize) -> bool {
    target != popup && (target != owner || frame)
}

#[cfg(windows)]
mod imp {
    use std::cell::{Cell, RefCell};

    use windows::Win32::{
        Foundation::{LPARAM, LRESULT, WPARAM},
        System::Threading::GetCurrentThreadId,
        UI::WindowsAndMessaging::{
            CallNextHookEx, HHOOK, MSG, PM_REMOVE, PostMessageW, SetWindowsHookExW,
            UnhookWindowsHookEx, WH_GETMESSAGE, WM_CLOSE, WM_LBUTTONDOWN, WM_MBUTTONDOWN,
            WM_NCLBUTTONDOWN, WM_NCMBUTTONDOWN, WM_NCPOINTERDOWN, WM_NCRBUTTONDOWN,
            WM_NCXBUTTONDOWN, WM_POINTERDOWN, WM_RBUTTONDOWN, WM_XBUTTONDOWN,
        },
    };

    use super::outside;
    use crate::{Result, native};

    thread_local! {
        /// The menus watched for, each with its owner.
        static WATCHED: RefCell<Vec<(isize, isize)>> = const { RefCell::new(Vec::new()) };
        static HOOK: Cell<Option<isize>> = const { Cell::new(None) };
    }

    /// Whether `message` is a button going down, and on a window's frame.
    fn press(message: u32) -> Option<bool> {
        match message {
            WM_LBUTTONDOWN | WM_RBUTTONDOWN | WM_MBUTTONDOWN | WM_XBUTTONDOWN
            | WM_POINTERDOWN => Some(false),
            WM_NCLBUTTONDOWN | WM_NCRBUTTONDOWN | WM_NCMBUTTONDOWN | WM_NCXBUTTONDOWN
            | WM_NCPOINTERDOWN => Some(true),
            _ => None,
        }
    }

    unsafe extern "system" fn presses(code: i32, wparam: WPARAM, lparam: LPARAM) -> LRESULT {
        if code >= 0 && wparam.0 as u32 == PM_REMOVE.0 {
            // SAFETY: for WH_GETMESSAGE, lparam points to the MSG taken from the queue.
            let message = unsafe { &*(lparam.0 as *const MSG) };
            if let Some(frame) = press(message.message) {
                let target = message.hwnd.0 as isize;
                WATCHED.with_borrow(|watched| {
                    for &(popup, owner) in watched {
                        if outside(target, frame, popup, owner) {
                            // SAFETY: posting to a window that is gone only fails.
                            let _ = unsafe {
                                PostMessageW(
                                    Some(native::hwnd(popup)),
                                    WM_CLOSE,
                                    WPARAM(0),
                                    LPARAM(0),
                                )
                            };
                        }
                    }
                });
            }
        }
        // SAFETY: passes the hook on, as every hook does.
        unsafe { CallNextHookEx(None, code, wparam, lparam) }
    }

    pub(super) fn watch(popup: isize, owner: isize) -> Result<()> {
        if HOOK.get().is_none() {
            // SAFETY: a hook of this thread's own, with a procedure of this program's, takes no
            // module.
            let hook = unsafe {
                SetWindowsHookExW(WH_GETMESSAGE, Some(presses), None, GetCurrentThreadId())
            }
            .map_err(|error| native::os("SetWindowsHookExW", &error))?;
            HOOK.set(Some(hook.0 as isize));
        }
        WATCHED.with_borrow_mut(|watched| watched.push((popup, owner)));
        Ok(())
    }

    pub(super) fn unwatch(popup: isize) {
        let none = WATCHED.with_borrow_mut(|watched| {
            watched.retain(|&(watched, _)| watched != popup);
            watched.is_empty()
        });
        if none && let Some(hook) = HOOK.take() {
            // SAFETY: the hook this thread set above.
            let _ = unsafe { UnhookWindowsHookEx(HHOOK(hook as *mut _)) };
        }
    }
}

#[cfg(not(windows))]
mod imp {
    use crate::{Error, Result};

    pub(super) fn watch(_: isize, _: isize) -> Result<()> {
        Err(Error::Unsupported)
    }

    pub(super) fn unwatch(_: isize) {}
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_a_press_on_the_menu_or_in_its_owners_own_area_is_inside() {
        let (menu, owner, page) = (1, 2, 3);
        assert!(!outside(menu, false, menu, owner));
        assert!(!outside(owner, false, menu, owner));
        // The page is a window inside the owner's.
        assert!(outside(page, false, menu, owner));
        // The owner's caption buttons and edges.
        assert!(outside(owner, true, menu, owner));
    }

    #[test]
    fn no_window_is_refused() {
        assert!(matches!(watch(0, 1), Err(Error::Invalid(_))));
        assert!(matches!(watch(1, 0), Err(Error::Invalid(_))));
    }
}
