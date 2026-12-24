//! The window procedure of the setup window: painting, dragging, what its buttons and keys answer,
//! and drawing the controls.

use windows::Win32::Foundation::{HWND, LPARAM, LRESULT, RECT, WPARAM};
use windows::Win32::Graphics::Gdi::{BeginPaint, EndPaint, InvalidateRect, PAINTSTRUCT};
use windows::Win32::UI::Controls::{
    CDDS_PREPAINT, CDIS_FOCUS, CDIS_HOT, CDIS_SELECTED, CDRF_DODEFAULT, CDRF_SKIPDEFAULT,
    NM_CUSTOMDRAW, NMCUSTOMDRAW, NMHDR,
};
use windows::Win32::UI::WindowsAndMessaging::{
    BM_GETCHECK, CREATESTRUCTW, DefWindowProcW, GWLP_USERDATA, GetClientRect, GetWindowLongPtrW,
    HTCAPTION, HTCLIENT, PostMessageW, SWP_NOACTIVATE, SWP_NOZORDER, SendMessageW,
    SetWindowLongPtrW, SetWindowPos, WM_CLOSE, WM_COMMAND, WM_DPICHANGED, WM_NCCREATE,
    WM_NCHITTEST, WM_NOTIFY, WM_NULL, WM_PAINT, WM_TIMER,
};

use super::Progress;
use super::paint::{self, PageView, Press};
use super::window::{BUTTONS, CHECKS, CLOSE, State};

/// Enter and Escape arrive as these commands.
const ENTER: usize = 1;
const ESCAPE: usize = 2;
/// `CDIS_SHOWKEYBOARDCUES`: the focus is shown, as the person is using the keyboard.
const SHOW_CUES: u32 = 0x200;

pub(super) unsafe extern "system" fn procedure(
    window: HWND,
    message: u32,
    wparam: WPARAM,
    lparam: LPARAM,
) -> LRESULT {
    if message == WM_NCCREATE {
        // SAFETY: with WM_NCCREATE `lparam` is the creation data, whose parameter is the state.
        unsafe {
            let create = &*(lparam.0 as *const CREATESTRUCTW);
            SetWindowLongPtrW(window, GWLP_USERDATA, create.lpCreateParams as isize);
        }
    }
    // SAFETY: the pointer is the boxed state, which outlives the window.
    let state = unsafe { (GetWindowLongPtrW(window, GWLP_USERDATA) as *const State).as_ref() };
    let Some(state) = state else {
        // SAFETY: passed on as it came.
        return unsafe { DefWindowProcW(window, message, wparam, lparam) };
    };
    match message {
        WM_PAINT => {
            draw_window(window, state);
            LRESULT(0)
        }
        WM_TIMER => {
            // SAFETY: this window; the empty message wakes its loop to see the work done.
            unsafe {
                let _ = InvalidateRect(Some(window), None, false);
                let _ = PostMessageW(Some(window), WM_NULL, WPARAM(0), LPARAM(0));
            }
            LRESULT(0)
        }
        WM_NCHITTEST => {
            // SAFETY: passed on as it came.
            let hit = unsafe { DefWindowProcW(window, message, wparam, lparam) };
            // The background drags the window.
            if hit.0 == HTCLIENT as isize {
                LRESULT(HTCAPTION as isize)
            } else {
                hit
            }
        }
        WM_COMMAND => {
            command(state, wparam.0 & 0xffff);
            LRESULT(0)
        }
        WM_CLOSE => {
            // Nothing stops an install part way.
            let busy = state.shown.try_borrow().is_ok_and(|shown| {
                shown.as_ref().is_some_and(|shown| shown.progress.is_some())
            });
            if !busy {
                state.answered.set(Some(None));
            }
            LRESULT(0)
        }
        WM_NOTIFY => {
            // SAFETY: with WM_NOTIFY `lparam` points at the control's header.
            let header = unsafe { &*(lparam.0 as *const NMHDR) };
            if header.code != NM_CUSTOMDRAW {
                return LRESULT(0);
            }
            // SAFETY: a button's custom draw sends this structure.
            let draw = unsafe { &*(lparam.0 as *const NMCUSTOMDRAW) };
            LRESULT(custom_draw(state, draw) as isize)
        }
        WM_DPICHANGED => {
            rescale(window, state, wparam, lparam);
            LRESULT(0)
        }
        // SAFETY: passed on as it came.
        _ => unsafe { DefWindowProcW(window, message, wparam, lparam) },
    }
}

fn draw_window(window: HWND, state: &State) {
    let mut paint_struct = PAINTSTRUCT::default();
    // SAFETY: painting this window, begun and ended here.
    unsafe {
        let dc = BeginPaint(window, &mut paint_struct);
        let mut area = RECT::default();
        let _ = GetClientRect(window, &mut area);
        if let (Ok(look), Ok(shown)) = (state.look.try_borrow(), state.shown.try_borrow())
            && let Some(look) = look.as_ref()
        {
            let view = shown.as_ref().map(|shown| PageView {
                icon: shown.icon,
                title: &shown.title,
                body: &shown.body,
                progress: shown.progress.as_deref().map(Progress::at),
                version: shown.version,
            });
            paint::page(look, dc, area, view);
        }
        let _ = EndPaint(window, &paint_struct);
    }
}

/// Takes a button pressed, or a key, as the page's answer.
fn command(state: &State, id: usize) {
    let answer = state.shown.try_borrow().ok().and_then(|shown| {
        let shown = shown.as_ref()?;
        if shown.progress.is_some() {
            return None;
        }
        match id {
            ENTER => shown
                .buttons
                .iter()
                .position(|(.., primary)| *primary)
                .map(Some),
            ESCAPE | CLOSE => Some(None),
            _ if (BUTTONS..CHECKS).contains(&id) => Some(Some(id - BUTTONS)),
            _ => None,
        }
    });
    if answer.is_some() {
        state.answered.set(answer);
    }
}

fn rescale(window: HWND, state: &State, wparam: WPARAM, lparam: LPARAM) {
    if let Ok(mut look) = state.look.try_borrow_mut() {
        let scale = (wparam.0 & 0xffff).max(96) as f32 / 96.0;
        let next = look.as_ref().map(|look| look.at_scale(scale));
        *look = next;
    }
    // SAFETY: with WM_DPICHANGED `lparam` is the rectangle Windows suggests for the new scale.
    unsafe {
        let area = &*(lparam.0 as *const RECT);
        let _ = SetWindowPos(
            window,
            None,
            area.left,
            area.top,
            area.right - area.left,
            area.bottom - area.top,
            SWP_NOZORDER | SWP_NOACTIVATE,
        );
    }
}

/// Draws a button or check box of the page in Sid's look.
fn custom_draw(state: &State, draw: &NMCUSTOMDRAW) -> u32 {
    if draw.dwDrawStage != CDDS_PREPAINT {
        return CDRF_DODEFAULT;
    }
    let (Ok(look), Ok(shown)) = (state.look.try_borrow(), state.shown.try_borrow()) else {
        return CDRF_DODEFAULT;
    };
    let (Some(look), Some(shown)) = (look.as_ref(), shown.as_ref()) else {
        return CDRF_DODEFAULT;
    };
    let window = draw.hdr.hwndFrom;
    let states = draw.uItemState.0;
    let press = Press {
        hot: states & CDIS_HOT.0 != 0,
        pressed: states & CDIS_SELECTED.0 != 0,
        // With keyboard cues only: a ring a click leaves behind reads as a fault.
        focus: states & CDIS_FOCUS.0 != 0 && states & SHOW_CUES != 0,
    };
    if window == shown.close {
        paint::close(look, draw.hdc, draw.rc, press);
    } else if let Some((_, label, primary)) =
        shown.buttons.iter().find(|(child, ..)| *child == window)
    {
        paint::button(look, draw.hdc, draw.rc, label, *primary, press);
    } else if let Some((_, label, note)) = shown.checks.iter().find(|(child, ..)| *child == window)
    {
        // SAFETY: the check box that asks to be drawn.
        let on = unsafe { SendMessageW(window, BM_GETCHECK, None, None) }.0 == 1;
        paint::check(look, draw.hdc, draw.rc, (label, note), on, press);
    } else {
        return CDRF_DODEFAULT;
    }
    CDRF_SKIPDEFAULT
}
