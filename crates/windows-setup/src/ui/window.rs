//! The setup window: borderless, 520 by 400 at the screen's scale, dragged by its background. It
//! draws a page itself and lays real buttons and check boxes over it, drawn in Sid's look, so that
//! the keyboard and screen readers find them.

use std::cell::{Cell, RefCell};
use std::ffi::c_void;
use std::sync::Arc;

use windows::Win32::Foundation::{HINSTANCE, HWND, LPARAM, POINT, WPARAM};
use windows::Win32::Graphics::Dwm::{
    DWMWA_WINDOW_CORNER_PREFERENCE, DWMWCP_ROUND, DwmSetWindowAttribute,
};
use windows::Win32::Graphics::Gdi::{
    GetMonitorInfoW, InvalidateRect, MONITOR_DEFAULTTONEAREST, MONITORINFO, MonitorFromPoint,
};
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::UI::HiDpi::GetDpiForWindow;
use windows::Win32::UI::Input::KeyboardAndMouse::SetFocus;
use windows::Win32::UI::WindowsAndMessaging::{
    BM_GETCHECK, BM_SETCHECK, BS_AUTOCHECKBOX, BS_DEFPUSHBUTTON, BS_PUSHBUTTON, CS_DROPSHADOW,
    CreateWindowExW, DestroyWindow, DispatchMessageW, GetCursorPos, GetMessageW, HMENU, IDC_ARROW,
    IsDialogMessageW, KillTimer, LoadCursorW, MSG, RegisterClassExW, SW_SHOW, SWP_NOACTIVATE,
    SWP_NOZORDER, SendMessageW, SetForegroundWindow, SetTimer, SetWindowPos, ShowWindow,
    TranslateMessage, WINDOW_STYLE, WNDCLASSEXW, WS_CHILD, WS_CLIPCHILDREN, WS_EX_APPWINDOW,
    WS_POPUP, WS_TABSTOP, WS_VISIBLE,
};
use windows::core::PCWSTR;

use super::look::Look;
use super::procedure::procedure;
use super::{Progress, wide};

pub(super) const WIDTH: i32 = 520;
pub(super) const HEIGHT: i32 = 400;
/// The ids of the controls: the cross, then the buttons and the check boxes of a page.
pub(super) const CLOSE: usize = 3;
pub(super) const BUTTONS: usize = 100;
pub(super) const CHECKS: usize = 200;
const TICK: usize = 1;

/// A button of a page. Enter presses the primary one.
pub(super) struct Button {
    label: &'static str,
    primary: bool,
    width: i32,
}

impl Button {
    pub(super) fn new(label: &'static str, primary: bool, width: i32) -> Self {
        Self {
            label,
            primary,
            width,
        }
    }
}

pub(super) struct Check {
    label: &'static str,
    note: &'static str,
    on: bool,
}

impl Check {
    pub(super) fn new(label: &'static str, note: &'static str, on: bool) -> Self {
        Self { label, note, on }
    }
}

/// What the window shows. `icon` is the top and side of the tile with Sid's mark.
pub(super) struct Page<'a> {
    pub(super) icon: (i32, i32),
    pub(super) title: &'a str,
    pub(super) body: &'a str,
    pub(super) progress: Option<Arc<Progress>>,
    pub(super) version: bool,
    pub(super) checks: Vec<Check>,
    pub(super) buttons: Vec<Button>,
}

/// The button pressed (none when the window was closed), and the boxes ticked.
pub(super) struct Answer {
    pub(super) button: Option<usize>,
    pub(super) checked: Vec<bool>,
}

/// The page on the screen, as the window's procedure reads it.
pub(super) struct Shown {
    pub(super) icon: (i32, i32),
    pub(super) title: String,
    pub(super) body: String,
    pub(super) progress: Option<Arc<Progress>>,
    pub(super) version: bool,
    /// Each box, its words and its note.
    pub(super) checks: Vec<(HWND, &'static str, &'static str)>,
    /// Each button, its words and whether it is the primary one.
    pub(super) buttons: Vec<(HWND, &'static str, bool)>,
    pub(super) close: HWND,
}

#[derive(Default)]
pub(super) struct State {
    pub(super) look: RefCell<Option<Look>>,
    pub(super) shown: RefCell<Option<Shown>>,
    /// The answer once there is one: a button, or none for closing.
    pub(super) answered: Cell<Option<Option<usize>>>,
}

pub(super) struct Window {
    window: HWND,
    instance: HINSTANCE,
    state: Box<State>,
}

fn checked(window: HWND) -> bool {
    // SAFETY: a check box of this window.
    unsafe { SendMessageW(window, BM_GETCHECK, None, None) }.0 == 1
}

impl Window {
    pub(super) fn open(title: &str) -> Result<Self, String> {
        let failed = |_| "Setup could not open its window.".to_owned();
        // SAFETY: the calls take constants, NUL-terminated strings that outlive them and, for
        // the class, a procedure of this program; the state outlives the window.
        unsafe {
            let instance: HINSTANCE = GetModuleHandleW(None).map_err(failed)?.into();
            let class = wide("SidSetupWindow");
            let registered = WNDCLASSEXW {
                cbSize: size_of::<WNDCLASSEXW>() as u32,
                style: CS_DROPSHADOW,
                lpfnWndProc: Some(procedure),
                hInstance: instance,
                hCursor: LoadCursorW(None, IDC_ARROW).map_err(failed)?,
                lpszClassName: PCWSTR(class.as_ptr()),
                ..Default::default()
            };
            if RegisterClassExW(&registered) == 0 {
                return Err("Setup could not open its window.".into());
            }
            let state = Box::<State>::default();
            let title = wide(title);
            let window = CreateWindowExW(
                WS_EX_APPWINDOW,
                PCWSTR(class.as_ptr()),
                PCWSTR(title.as_ptr()),
                WS_POPUP | WS_CLIPCHILDREN,
                0,
                0,
                WIDTH,
                HEIGHT,
                None,
                None,
                Some(instance),
                Some(std::ptr::from_ref::<State>(&state).cast::<c_void>()),
            )
            .map_err(failed)?;
            // Windows 11 rounds its corners; an older one keeps them square.
            let round = DWMWCP_ROUND;
            let _ = DwmSetWindowAttribute(
                window,
                DWMWA_WINDOW_CORNER_PREFERENCE,
                std::ptr::from_ref(&round).cast(),
                size_of_val(&round) as u32,
            );
            let scale = GetDpiForWindow(window).max(96) as f32 / 96.0;
            *state.look.borrow_mut() = Some(Look::new(instance, scale));
            center(window, scale);
            let _ = ShowWindow(window, SW_SHOW);
            let _ = SetForegroundWindow(window);
            Ok(Self {
                window,
                instance,
                state,
            })
        }
    }

    /// Shows `page` until a button is pressed, the window is closed or, on a page with a bar, its
    /// work is done.
    pub(super) fn show(&mut self, page: Page<'_>) -> Answer {
        self.clear();
        let working = page.progress.is_some();
        let close = self.child(CLOSE, "Close", BS_PUSHBUTTON, !working);
        let checks = page
            .checks
            .iter()
            .enumerate()
            .map(|(index, check)| {
                let button = self.child(CHECKS + index, check.label, BS_AUTOCHECKBOX, true);
                if check.on {
                    // SAFETY: a check box of this window; 1 ticks it.
                    unsafe { SendMessageW(button, BM_SETCHECK, Some(WPARAM(1)), Some(LPARAM(0))) };
                }
                (button, check.label, check.note)
            })
            .collect();
        let buttons = page
            .buttons
            .iter()
            .enumerate()
            .map(|(index, button)| {
                let kind = if button.primary {
                    BS_DEFPUSHBUTTON
                } else {
                    BS_PUSHBUTTON
                };
                let window = self.child(BUTTONS + index, button.label, kind, true);
                (window, button.label, button.primary)
            })
            .collect();
        let widths: Vec<i32> = page.buttons.iter().map(|button| button.width).collect();
        let progress = page.progress.clone();
        *self.state.shown.borrow_mut() = Some(Shown {
            icon: page.icon,
            title: page.title.to_owned(),
            body: page.body.to_owned(),
            progress: page.progress,
            version: page.version,
            checks,
            buttons,
            close,
        });
        self.arrange(&widths);
        self.state.answered.set(None);
        let primary = self.state.shown.borrow().as_ref().and_then(|shown| {
            let found = shown.buttons.iter().find(|(.., primary)| *primary);
            found.map(|(window, ..)| *window)
        });
        // SAFETY: the window and its primary button are this one's.
        unsafe {
            if let Some(primary) = primary {
                let _ = SetFocus(Some(primary));
            }
            if working {
                SetTimer(Some(self.window), TICK, 100, None);
            }
            let _ = InvalidateRect(Some(self.window), None, false);
        }
        self.run(progress.as_deref(), &widths);
        if working {
            // SAFETY: the timer set above.
            let _ = unsafe { KillTimer(Some(self.window), TICK) };
        }
        let checked = self.state.shown.borrow().as_ref().map(|shown| {
            shown
                .checks
                .iter()
                .map(|(window, ..)| checked(*window))
                .collect()
        });
        Answer {
            button: self.state.answered.get().flatten(),
            checked: checked.unwrap_or_default(),
        }
    }

    /// The message loop of one page.
    fn run(&self, progress: Option<&Progress>, widths: &[i32]) {
        let mut scale = self.scale();
        let mut message = MSG::default();
        loop {
            let done = match progress {
                Some(progress) => progress.done(),
                None => self.state.answered.get().is_some(),
            };
            if done {
                return;
            }
            // SAFETY: `message` is a valid out-parameter; the window is this one's.
            unsafe {
                if !GetMessageW(&mut message, None, 0, 0).as_bool() {
                    return;
                }
                if !IsDialogMessageW(self.window, &message).as_bool() {
                    let _ = TranslateMessage(&message);
                    DispatchMessageW(&message);
                }
            }
            // Moved to a screen of another scale.
            if self.scale() != scale {
                scale = self.scale();
                self.arrange(widths);
            }
        }
    }

    fn scale(&self) -> f32 {
        self.state
            .look
            .borrow()
            .as_ref()
            .map_or(1.0, |look| look.scale)
    }

    fn child(&self, id: usize, words: &str, kind: i32, shown: bool) -> HWND {
        let (class, words) = (wide("BUTTON"), wide(words));
        let mut style = WINDOW_STYLE(kind as u32) | WS_CHILD | WS_TABSTOP;
        if shown {
            style |= WS_VISIBLE;
        }
        // SAFETY: the strings are NUL-terminated and outlive the call; the parent is this window.
        unsafe {
            CreateWindowExW(
                Default::default(),
                PCWSTR(class.as_ptr()),
                PCWSTR(words.as_ptr()),
                style,
                0,
                0,
                0,
                0,
                Some(self.window),
                Some(HMENU(std::ptr::without_provenance_mut(id))),
                Some(self.instance),
                None,
            )
        }
        .unwrap_or_default()
    }

    /// Puts the page's controls where the design has them.
    fn arrange(&self, widths: &[i32]) {
        let scale = self.scale();
        let px = |value: i32| (value as f32 * scale).round() as i32;
        let put = |window: HWND, x: i32, y: i32, width: i32, height: i32| {
            // SAFETY: a child of this window.
            let _ = unsafe {
                SetWindowPos(
                    window,
                    None,
                    px(x),
                    px(y),
                    px(width),
                    px(height),
                    SWP_NOZORDER | SWP_NOACTIVATE,
                )
            };
        };
        let shown = self.state.shown.borrow();
        let Some(shown) = shown.as_ref() else {
            return;
        };
        put(shown.close, WIDTH - 46, 0, 46, 34);
        // The boxes stand under the words, one below the other.
        let mut y = shown.icon.0 + shown.icon.1 + 122;
        for (window, _, note) in &shown.checks {
            let height = if note.is_empty() { 20 } else { 38 };
            put(*window, 110, y, 300, height);
            y += height + 14;
        }
        let gap = 10;
        let all: i32 = widths.iter().sum::<i32>() + gap * (widths.len() as i32 - 1).max(0);
        let bottom = if shown.checks.len() > 1 { 24 } else { 28 };
        let mut x = (WIDTH - all) / 2;
        for ((window, ..), width) in shown.buttons.iter().zip(widths) {
            put(*window, x, HEIGHT - bottom - 40, *width, 40);
            x += width + gap;
        }
    }

    fn clear(&mut self) {
        if let Some(shown) = self.state.shown.borrow_mut().take() {
            let windows = shown
                .checks
                .iter()
                .map(|(window, ..)| *window)
                .chain(shown.buttons.iter().map(|(window, ..)| *window))
                .chain([shown.close]);
            for window in windows {
                // SAFETY: a child of this window, not used again.
                let _ = unsafe { DestroyWindow(window) };
            }
        }
    }
}

impl Drop for Window {
    fn drop(&mut self) {
        self.clear();
        // SAFETY: this window, not used again.
        let _ = unsafe { DestroyWindow(self.window) };
    }
}

/// Puts the window in the middle of the screen the pointer is on.
fn center(window: HWND, scale: f32) {
    let (width, height) = (
        (WIDTH as f32 * scale).round() as i32,
        (HEIGHT as f32 * scale).round() as i32,
    );
    // SAFETY: valid out-parameters; the window is the caller's.
    unsafe {
        let mut point = POINT::default();
        let _ = GetCursorPos(&mut point);
        let monitor = MonitorFromPoint(point, MONITOR_DEFAULTTONEAREST);
        let mut info = MONITORINFO {
            cbSize: size_of::<MONITORINFO>() as u32,
            ..Default::default()
        };
        if !GetMonitorInfoW(monitor, &mut info).as_bool() {
            return;
        }
        let area = info.rcWork;
        let _ = SetWindowPos(
            window,
            None,
            area.left + (area.right - area.left - width) / 2,
            area.top + (area.bottom - area.top - height) / 2,
            width,
            height,
            SWP_NOZORDER,
        );
    }
}
