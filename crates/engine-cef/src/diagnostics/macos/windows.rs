//! Sid's windows as AppKit and the window server see them. `check` looks at every window that
//! AppKit shows and says when one is in no Space, which puts it on no screen though Sid runs and
//! AppKit counts it shown, has it brought back (`rescue.rs`), and says when it is in a Space
//! again. `occlusion` says when a browser window can no longer be seen or can be again, and
//! `snapshot` writes every window out, for the log and for a report. All of it runs on the main
//! thread, where AppKit's windows live.

use std::{
    cell::RefCell,
    collections::HashMap,
    ffi::{CStr, c_char},
    time::Instant,
};

use cocoa::{
    base::{BOOL, YES, id, nil},
    foundation::{NSAutoreleasePool, NSRect},
};
use objc::{class, msg_send, sel, sel_impl};

use super::{observe, rescue, spaces};
use crate::{diagnostics::line, host::macos::lost_windows};

/// `NSWindowOcclusionStateVisible`: some of the window can be seen.
const OCCLUSION_VISIBLE: usize = 1 << 1;

unsafe extern "C" {
    fn object_getClassName(object: id) -> *const c_char;
}

#[derive(Default)]
struct State {
    /// The windows AppKit shows that are in no Space, and since when.
    lost: HashMap<isize, Instant>,
    /// Whether each browser window could be seen at its last occlusion change.
    seen: HashMap<isize, bool>,
    /// That this Mac cannot say which Spaces a window is in has been said.
    unknown_said: bool,
}

thread_local! { static STATE: RefCell<State> = RefCell::default(); }

/// What AppKit says of one window.
struct Facts {
    number: isize,
    class: String,
    level: isize,
    shown: bool,
    minimized: bool,
    alpha: f64,
    seen: bool,
    on_active_space: bool,
    key: bool,
    main: bool,
    parent: isize,
    children: usize,
    /// An `NSPanel`: an alert, such as Sid's question whether a program may use it, or another
    /// panel. On macOS 26 an alert panel is in no Space and a glass window it holds draws it.
    panel: bool,
    frame: NSRect,
}

impl Facts {
    /// SAFETY: `window` is a live window of the app's, on the main thread.
    unsafe fn of(window: id) -> Self {
        // SAFETY: as the caller says; only AppKit's properties of the window are read.
        unsafe {
            let flag = |value: BOOL| value == YES;
            let parent: id = msg_send![window, parentWindow];
            let children: id = msg_send![window, childWindows];
            let occlusion: usize = msg_send![window, occlusionState];
            let class = object_getClassName(window);
            Self {
                number: msg_send![window, windowNumber],
                class: if class.is_null() {
                    String::new()
                } else {
                    CStr::from_ptr(class).to_string_lossy().into_owned()
                },
                level: msg_send![window, level],
                shown: flag(msg_send![window, isVisible]),
                minimized: flag(msg_send![window, isMiniaturized]),
                alpha: msg_send![window, alphaValue],
                seen: occlusion & OCCLUSION_VISIBLE != 0,
                on_active_space: flag(msg_send![window, isOnActiveSpace]),
                key: flag(msg_send![window, isKeyWindow]),
                main: flag(msg_send![window, isMainWindow]),
                parent: if parent.is_null() {
                    0
                } else {
                    msg_send![parent, windowNumber]
                },
                children: if children.is_null() {
                    0
                } else {
                    msg_send![children, count]
                },
                panel: flag(msg_send![window, isKindOfClass: class!(NSPanel)]),
                frame: msg_send![window, frame],
            }
        }
    }

    /// A browser window or another of Sid's own windows that stands alone on the screen: not a
    /// page's window over one, a menu, a panel or a tooltip. An alert is a panel at the windows'
    /// level, in no Space while it is shown on macOS 26: 2.9.0 took Sid's question whether a
    /// program may use it for a lost window and moved it twice (2026-12-21 09:02).
    fn stands_alone(&self) -> bool {
        self.level == 0 && self.parent == 0 && self.number > 0 && !self.panel
    }

    /// `window 0x2d6e (GPUIWindow)`: the number as the window server writes it in its own log.
    fn name(&self) -> String {
        format!("window {:#x} ({})", self.number, self.class)
    }

    fn describe(&self, spaces: Option<&[u64]>) -> String {
        let yes = |value: bool| if value { "yes" } else { "no" };
        let spaces = match spaces {
            Some([]) => "none".to_owned(),
            Some(spaces) => spaces
                .iter()
                .map(u64::to_string)
                .collect::<Vec<_>>()
                .join(", "),
            None => "?".to_owned(),
        };
        format!(
            "{} level {}, shown {}, minimized {}, alpha {:.2}, can be seen {}, on this Space {}, \
             Spaces {spaces}, key {}, main {}, parent {}, child windows {}, frame {:.0},{:.0} {:.0}x{:.0}",
            self.name(),
            self.level,
            yes(self.shown),
            yes(self.minimized),
            self.alpha,
            yes(self.seen),
            yes(self.on_active_space),
            yes(self.key),
            yes(self.main),
            if self.parent == 0 {
                "-".to_owned()
            } else {
                format!("{:#x}", self.parent)
            },
            self.children,
            self.frame.origin.x,
            self.frame.origin.y,
            self.frame.size.width,
            self.frame.size.height,
        )
    }
}

/// Every window of the app's, each read once.
fn windows() -> Vec<Facts> {
    // SAFETY: AppKit's list of the app's windows, read on the main thread inside a pool.
    unsafe {
        let pool = NSAutoreleasePool::new(nil);
        let app: id = msg_send![class!(NSApplication), sharedApplication];
        let windows: id = msg_send![app, windows];
        let count: usize = if windows.is_null() {
            0
        } else {
            msg_send![windows, count]
        };
        let facts = (0..count)
            .map(|index| {
                let window: id = msg_send![windows, objectAtIndex: index];
                Facts::of(window)
            })
            .collect();
        pool.drain();
        facts
    }
}

fn app_hidden() -> bool {
    // SAFETY: A property of the application, on the main thread.
    unsafe {
        let app: id = msg_send![class!(NSApplication), sharedApplication];
        let hidden: BOOL = msg_send![app, isHidden];
        hidden == YES
    }
}

/// Looks at every window AppKit shows, after `reason`, says which is in no Space or is in one
/// again, and brings back those in no Space for a moment.
pub(super) fn check(reason: &str) {
    look(reason, false);
}

/// The person asked for Sid's windows, after `reason` (a click on Sid in the Dock): as `check`,
/// with a window in no Space brought back at once, and again.
pub(super) fn check_asked(reason: &str) {
    look(reason, true);
}

fn look(reason: &str, asked: bool) {
    lost_windows::settle();
    let hidden = app_hidden();
    let windows = windows();
    let mut lost_now = Vec::new();
    for window in &windows {
        if hidden
            || !window.stands_alone()
            || !window.shown
            || window.minimized
            || window.alpha < 0.01
        {
            continue;
        }
        let Some(spaces) = spaces::of(window.number) else {
            STATE.with_borrow_mut(|state| {
                if !state.unknown_said {
                    state.unknown_said = true;
                    line(
                        "window",
                        "this Mac does not say which Spaces windows are in: no Space check",
                    );
                }
            });
            return;
        };
        if spaces.is_empty() {
            lost_now.push(window.number);
            // Said once, when first found; the time it was first found is kept.
            let new = STATE.with_borrow_mut(|state| {
                if state.lost.contains_key(&window.number) {
                    return false;
                }
                state.lost.insert(window.number, Instant::now());
                true
            });
            if new {
                line(
                    "window",
                    &format!(
                        "{} is shown by AppKit but is in no Space, so no screen shows it (after {reason})",
                        window.name()
                    ),
                );
                for row in snapshot() {
                    line("window", &format!("| {row}"));
                }
                observe::look_again(rescue::first_look());
            }
        }
    }
    // The windows that were lost and are not now: in a Space again, minimized, hidden or closed.
    let back: Vec<(isize, Instant)> = STATE.with_borrow_mut(|state| {
        let back: Vec<isize> = state
            .lost
            .keys()
            .copied()
            .filter(|number| !lost_now.contains(number))
            .collect();
        back.into_iter()
            .filter_map(|number| state.lost.remove(&number).map(|since| (number, since)))
            .collect()
    });
    for (number, since) in back {
        let tries = match rescue::forget(number) {
            0 => String::new(),
            count => format!(" and {count} of Sid's tries to bring it back"),
        };
        let now = windows.iter().find(|window| window.number == number);
        let state = match now {
            None => "closed".to_owned(),
            Some(window) => match spaces::of(window.number) {
                Some(spaces) if !spaces.is_empty() => format!(
                    "in Space {} again",
                    spaces
                        .iter()
                        .map(u64::to_string)
                        .collect::<Vec<_>>()
                        .join(", ")
                ),
                _ => "no longer shown".to_owned(),
            },
        };
        line(
            "window",
            &format!(
                "window {number:#x} is {state}, {:.1} s after it was found in no Space{tries} \
                 (after {reason})",
                since.elapsed().as_secs_f64()
            ),
        );
    }
    let lost: Vec<(isize, Instant)> = STATE.with_borrow(|state| {
        lost_now
            .iter()
            .filter_map(|number| state.lost.get(number).map(|since| (*number, *since)))
            .collect()
    });
    rescue::run(&lost, asked);
}

/// A window's occlusion changed: says when a window that stands alone, a browser window, could
/// be seen and no longer can, or the other way.
///
/// SAFETY: `window` is the live window of the notification, on the main thread.
pub(super) unsafe fn occlusion(window: id) {
    // SAFETY: as the caller says.
    let window = unsafe { Facts::of(window) };
    if !window.stands_alone() {
        return;
    }
    let before = STATE.with_borrow_mut(|state| state.seen.insert(window.number, window.seen));
    if before == Some(window.seen) {
        return;
    }
    let now = if window.seen {
        "can be seen".to_owned()
    } else {
        format!(
            "cannot be seen: covered, or on no screen (shown {}, on this Space {})",
            if window.shown { "yes" } else { "no" },
            if window.on_active_space { "yes" } else { "no" }
        )
    };
    line("window", &format!("{} {now}", window.name()));
}

/// Something else happened to a window (`minimized`, `closing`): said for the windows that
/// stand alone and for pages' windows.
///
/// SAFETY: `window` is the live window of the notification, on the main thread.
pub(super) unsafe fn event(window: id, what: &str) {
    // SAFETY: as the caller says.
    let window = unsafe { Facts::of(window) };
    if window.level != 0 {
        return;
    }
    if what == "closing" {
        STATE.with_borrow_mut(|state| {
            state.seen.remove(&window.number);
        });
    }
    line("window", &format!("{} {what}", window.name()));
}

/// The screens with their Spaces, the app, and every window, one line each.
pub(super) fn snapshot() -> Vec<String> {
    let mut rows = spaces::screens();
    // SAFETY: Properties of the application, on the main thread.
    let active = unsafe {
        let app: id = msg_send![class!(NSApplication), sharedApplication];
        let active: BOOL = msg_send![app, isActive];
        active == YES
    };
    rows.push(format!(
        "app: in front {}, hidden {}",
        if active { "yes" } else { "no" },
        if app_hidden() { "yes" } else { "no" }
    ));
    for window in windows() {
        let spaces = spaces::of(window.number);
        rows.push(window.describe(spaces.as_deref()));
    }
    rows
}

#[cfg(test)]
mod tests {
    use cocoa::foundation::{NSPoint, NSRect, NSSize};

    use super::Facts;

    fn browser_window() -> Facts {
        Facts {
            number: 0x2d6e,
            class: "GPUIWindow".to_owned(),
            level: 0,
            shown: true,
            minimized: false,
            alpha: 1.0,
            seen: false,
            on_active_space: false,
            key: false,
            main: true,
            parent: 0,
            children: 1,
            panel: false,
            frame: NSRect::new(NSPoint::new(63.0, 24.0), NSSize::new(1691.0, 970.0)),
        }
    }

    #[test]
    fn a_window_reads_as_the_window_servers_log_names_it() {
        let window = browser_window();
        assert_eq!(window.name(), "window 0x2d6e (GPUIWindow)");
        let row = window.describe(Some(&[]));
        assert!(
            row.starts_with("window 0x2d6e (GPUIWindow) level 0, shown yes"),
            "{row}"
        );
        assert!(row.contains("Spaces none"), "{row}");
        assert!(
            row.contains("parent -, child windows 1, frame 63,24 1691x970"),
            "{row}"
        );
        assert!(window.describe(Some(&[4, 5])).contains("Spaces 4, 5"));
        assert!(window.describe(None).contains("Spaces ?"));
    }

    #[test]
    fn only_windows_that_stand_alone_are_checked() {
        assert!(browser_window().stands_alone());
        let page = Facts {
            parent: 0x2d6e,
            number: 0x30ea,
            ..browser_window()
        };
        assert!(
            !page.stands_alone(),
            "a page's window goes with its browser window"
        );
        let menu = Facts {
            level: 101,
            ..browser_window()
        };
        assert!(
            !menu.stands_alone(),
            "menus and panels are in no Space of their own"
        );
        let alert = Facts {
            class: "_NSAlertPanel".to_owned(),
            panel: true,
            ..browser_window()
        };
        assert!(
            !alert.stands_alone(),
            "an alert is in no Space while a glass window it holds draws it"
        );
    }
}
