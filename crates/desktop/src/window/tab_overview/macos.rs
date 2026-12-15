//! The trackpad's pinches on macOS. A monitor of the app sees every magnify event, whichever window
//! it goes to (Sid's, or a page's above it), and lets it go on to that window unchanged, so a page
//! still zooms with it. A pinch that asks for something is kept for the browser window it was made
//! over, which takes it at its next poll.
#![allow(unexpected_cfgs)]

use std::{cell::RefCell, sync::Once, time::Instant};

use block::ConcreteBlock;
use cocoa::base::id;
use gpui::Window;
use objc::{class, msg_send, sel, sel_impl};
use raw_window_handle::{HasWindowHandle, RawWindowHandle};

use super::pinch::{Gesture, Phase, Pinch};

/// `NSEventMaskMagnify`.
const MAGNIFY: u64 = 1 << 30;
/// Pinches kept for windows that have not taken them yet.
const KEPT: usize = 8;

static INSTALLED: Once = Once::new();

thread_local! {
    static PINCH: RefCell<Pinch> = RefCell::default();
    /// The pinches made, with the number of the window each was made over.
    static MADE: RefCell<Vec<(isize, Gesture)>> = const { RefCell::new(Vec::new()) };
}

/// Starts watching the trackpad's pinches, once for the app.
pub(super) fn install() {
    INSTALLED.call_once(|| {
        let handler = ConcreteBlock::new(|event: id| -> id {
            // SAFETY: AppKit hands the event over on the main thread, for this call.
            unsafe { seen(event) };
            event
        })
        .copy();
        // SAFETY: A class method on the main thread. The monitor and its block are kept for the
        // app's life: the monitor is never removed.
        unsafe {
            let monitor: id = msg_send![class!(NSEvent), addLocalMonitorForEventsMatchingMask: MAGNIFY handler: &*handler];
            let _: id = msg_send![monitor, retain];
        }
        std::mem::forget(handler);
    });
}

unsafe fn seen(event: id) {
    unsafe {
        let phase: u64 = msg_send![event, phase];
        // NSEventPhaseBegan; Stationary and Changed; Ended and Cancelled.
        let phase = match phase {
            1 => Phase::Began,
            2 | 4 => Phase::Changed,
            8 | 16 => Phase::Ended,
            _ => return,
        };
        let magnification: f64 = msg_send![event, magnification];
        let Some(gesture) =
            PINCH.with_borrow_mut(|pinch| pinch.event(phase, magnification, Instant::now()))
        else {
            return;
        };
        let number = top_window_number(msg_send![event, window]);
        MADE.with_borrow_mut(|made| {
            made.push((number, gesture));
            let extra = made.len().saturating_sub(KEPT);
            made.drain(..extra);
        });
    }
}

/// The number of the window at the top of `window`'s parents: a page's window is a child of the
/// browser window it is shown in.
unsafe fn top_window_number(mut window: id) -> isize {
    unsafe {
        if window.is_null() {
            return -1;
        }
        loop {
            let parent: id = msg_send![window, parentWindow];
            if parent.is_null() {
                break;
            }
            window = parent;
        }
        msg_send![window, windowNumber]
    }
}

/// The pinches made over `window`, taken.
pub(super) fn take(window: &Window) -> Vec<Gesture> {
    let Some(number) = number(window) else {
        return Vec::new();
    };
    MADE.with_borrow_mut(|made| {
        let mut taken = Vec::new();
        made.retain(|(over, gesture)| {
            if *over == number {
                taken.push(*gesture);
                false
            } else {
                true
            }
        });
        taken
    })
}

fn number(window: &Window) -> Option<isize> {
    let RawWindowHandle::AppKit(handle) = HasWindowHandle::window_handle(window).ok()?.as_raw()
    else {
        return None;
    };
    let view: id = handle.ns_view.as_ptr().cast();
    // SAFETY: GPUI's own view, on the main thread.
    unsafe {
        let ns_window: id = msg_send![view, window];
        if ns_window.is_null() {
            return None;
        }
        Some(msg_send![ns_window, windowNumber])
    }
}
