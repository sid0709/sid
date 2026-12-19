//! The HutchPet: Sid's sloth in a small window of its own that floats over every app and acts out what the agent
//! does, so a person at work elsewhere sees at a glance when Sid is busy, waits for them or is done (owner, 12-19:
//! "a floating HutchPet like in Codex"). The `hutchpet` crate holds the clips and which one plays when; this module
//! keeps the window, and `want.rs` reads the agent.
//!
//! Settings > Appearance shows or hides it and picks who plays it (the frontmost browser window's profile decides).
//! A press brings Sid forward with the agent's panel open, a drag moves it, a right press makes it dance. It only
//! reads the missions of the browser windows through the harness's board: nothing here changes what the agent does.

mod place;
mod view;
mod want;

use std::time::Duration;

use browser_core::PetCharacter;
use gpui::{
    App, AppContext as _, Global, Pixels, Point, Timer, WindowBackgroundAppearance, WindowBounds,
    WindowHandle, WindowKind, WindowOptions,
};

use crate::window::BrowserWindow;
use view::PetView;

/// How often the app looks at the agent and at the setting.
const LOOK_EVERY: Duration = Duration::from_millis(250);

/// What the app keeps for the sloth.
#[derive(Default)]
struct PetState {
    window: Option<WindowHandle<PetView>>,
    /// Where the person left it, so that it comes back there.
    origin: Option<Point<Pixels>>,
}

impl Global for PetState {}

/// What the browser windows say: whether to show the sloth, who plays it, what the agent calls for, and the window a
/// press brings forward.
pub(super) struct Reading {
    pub shown: bool,
    pub character: PetCharacter,
    pub want: hutchpet::Want,
    pub target: Option<WindowHandle<BrowserWindow>>,
}

/// Looks at the agent and the setting a few times a second for as long as Sid runs.
pub(crate) fn start(cx: &mut App) {
    cx.spawn(async move |cx| {
        loop {
            Timer::after(LOOK_EVERY).await;
            if cx.update(sync).is_err() {
                break;
            }
        }
    })
    .detach();
}

/// Opens, closes or updates the sloth's window to match what the browser windows say.
fn sync(cx: &mut App) {
    let reading = want::read(cx);
    if !reading.shown {
        close(cx);
        return;
    }
    let character = match reading.character {
        PetCharacter::Male => hutchpet::Character::Male,
        PetCharacter::Female => hutchpet::Character::Female,
    };
    let open = cx.default_global::<PetState>().window;
    let Some(window) = open.or_else(|| open_window(character, cx)) else {
        return;
    };
    let alive = window.update(cx, |view, window, cx| {
        view.set_reading(character, reading.want, reading.target, window, cx);
    });
    if alive.is_err() {
        // The window went (the system closed it): open it again on the next look.
        cx.default_global::<PetState>().window = None;
    }
}

fn open_window(character: hutchpet::Character, cx: &mut App) -> Option<WindowHandle<PetView>> {
    let origin = cx.default_global::<PetState>().origin;
    let bounds = place::bounds(origin, cx);
    let options = WindowOptions {
        window_bounds: Some(WindowBounds::Windowed(bounds)),
        titlebar: None,
        // A panel over every app that never takes the keys or brings Sid forward by being there.
        focus: false,
        show: true,
        kind: WindowKind::PopUp,
        is_movable: true,
        is_resizable: false,
        is_minimizable: false,
        window_background: WindowBackgroundAppearance::Transparent,
        ..Default::default()
    };
    let window = cx
        .open_window(options, |window, cx| {
            place::bare(window);
            place::keep_up(window);
            cx.new(|cx| PetView::new(character, window, cx))
        })
        .ok()?;
    cx.default_global::<PetState>().window = Some(window);
    Some(window)
}

/// Closes the sloth's window, keeping where it stood.
fn close(cx: &mut App) {
    let Some(window) = cx.default_global::<PetState>().window.take() else {
        return;
    };
    let origin = window
        .update(cx, |_, window, _| {
            let origin = place::origin(window);
            window.remove_window();
            origin
        })
        .ok();
    if let Some(origin) = origin {
        cx.default_global::<PetState>().origin = Some(origin);
    }
}
