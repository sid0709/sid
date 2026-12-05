//! The lock of private windows. With Lock private windows on (macOS), a private window hides
//! its tabs and pages once Sid is in the background, and shows them again after Touch ID or
//! the Mac password.

use std::time::{Duration, Instant};

use gpui::{Context, Div, FontWeight, Window, div, prelude::*, px, rgb};

use super::BrowserWindow;
use crate::locale::t;

/// How often a private window looks whether Sid went to the background.
const CHECK_EVERY: Duration = Duration::from_millis(500);
/// How long after an unlock the window waits before looking again, while the system's
/// dialog hands focus back to Sid.
const AFTER_UNLOCK: Duration = Duration::from_secs(2);

#[derive(Default)]
pub(crate) struct PrivateLock {
    locked: bool,
    unlocking: bool,
    checked: Option<Instant>,
    error: Option<String>,
}

impl PrivateLock {
    pub(crate) fn locked(&self) -> bool {
        self.locked
    }

    /// Whether a window with the lock on should lock now: Sid is in the background, and the
    /// window neither is locked nor waits for an unlock, nor looked a moment ago.
    fn due(&mut self, now: Instant, background: impl FnOnce() -> bool) -> bool {
        if self.locked
            || self.unlocking
            || self
                .checked
                .is_some_and(|at| now.saturating_duration_since(at) < CHECK_EVERY)
        {
            return false;
        }
        self.checked = Some(now);
        background()
    }
}

impl BrowserWindow {
    /// Locks a private window once Sid is in the background, when its profile asks for that.
    pub(super) fn check_private_lock(&mut self, cx: &mut Context<Self>) {
        if !self.kind.is_private() || !self.profile.preferences.web.lock_private {
            return;
        }
        if self.private_lock.due(Instant::now(), sid_in_background) {
            self.private_lock.locked = true;
            self.private_lock.error = None;
            self.dismiss_popup();
            self.engine.focus(false);
            self.engine.hide_active();
            self.engine.hide_secondary();
            cx.notify();
        }
    }

    fn unlock_private(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.private_lock.unlocking {
            return;
        }
        self.private_lock.unlocking = true;
        self.private_lock.error = None;
        cx.notify();
        cx.spawn_in(window, async move |view, cx| {
            let result = crate::private_data::confirm_unlock().await;
            let _ = view.update_in(cx, |browser, window, cx| {
                let lock = &mut browser.private_lock;
                lock.unlocking = false;
                lock.checked = Some(Instant::now() + AFTER_UNLOCK);
                match result {
                    Ok(()) => {
                        lock.locked = false;
                        browser.focus_page(window);
                    }
                    Err(error) => lock.error = Some(error),
                }
                cx.notify();
            });
        })
        .detach();
    }

    /// What a locked window shows in place of its tabs, toolbar and pages.
    pub(super) fn lock_screen(&self, cx: &Context<Self>) -> Div {
        let palette = crate::chrome::palette(self.is_light());
        let unlock = crate::toolbar::round_button("private-unlock", 32., palette, false)
            .px(px(18.))
            .w_auto()
            .bg(rgb(crate::lively::ACCENT))
            .text_color(rgb(0xffffff))
            .child(t(if self.private_lock.unlocking {
                "Unlocking…"
            } else {
                "Unlock"
            }))
            .on_click(cx.listener(|browser, _, window, cx| browser.unlock_private(window, cx)));
        div()
            .size_full()
            .flex()
            .flex_col()
            .items_center()
            .justify_center()
            .gap(px(12.))
            .bg(rgb(palette.canvas))
            .text_color(rgb(palette.ink))
            .child(crate::icons::icon("lock-fill", 28., palette.muted))
            .child(
                div()
                    .text_size(px(17.))
                    .font_weight(FontWeight::SEMIBOLD)
                    .child(t("Private Window Locked")),
            )
            .child(
                div()
                    .text_size(px(13.))
                    .text_color(rgb(palette.muted))
                    .child(t(
                        "Unlock with Touch ID or your Mac password to see its tabs.",
                    )),
            )
            .child(unlock)
            .children(self.private_lock.error.clone().map(|error| {
                div()
                    .text_size(px(12.))
                    .text_color(rgb(palette.muted))
                    .child(error)
            }))
    }
}

/// Whether another app is in front of Sid.
#[cfg(target_os = "macos")]
fn sid_in_background() -> bool {
    use cocoa::base::{BOOL, NO, id, nil};
    use objc::{class, msg_send, sel, sel_impl};
    // SAFETY: called on the main thread, where GPUI runs the window's code.
    unsafe {
        let app: id = msg_send![class!(NSApplication), sharedApplication];
        if app == nil {
            return false;
        }
        let active: BOOL = msg_send![app, isActive];
        active == NO
    }
}

#[cfg(not(target_os = "macos"))]
fn sid_in_background() -> bool {
    false
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_window_locks_once_in_the_background() {
        let mut lock = PrivateLock::default();
        let start = Instant::now();
        assert!(!lock.due(start, || false));
        // Looked a moment ago.
        assert!(!lock.due(start + Duration::from_millis(100), || true));
        assert!(lock.due(start + CHECK_EVERY, || true));
    }

    #[test]
    fn a_locked_or_unlocking_window_does_not_look() {
        let start = Instant::now();
        let mut lock = PrivateLock {
            locked: true,
            ..PrivateLock::default()
        };
        assert!(!lock.due(start, || panic!("a locked window does not look")));
        let mut lock = PrivateLock {
            unlocking: true,
            ..PrivateLock::default()
        };
        assert!(!lock.due(start, || panic!("an unlocking window does not look")));
        let mut lock = PrivateLock {
            checked: Some(start + AFTER_UNLOCK),
            ..PrivateLock::default()
        };
        assert!(!lock.due(start + Duration::from_secs(1), || true));
        assert!(lock.due(start + AFTER_UNLOCK + CHECK_EVERY, || true));
    }
}
