//! The HutchPet: Sid's sloth in a small window of its own that floats over every app and acts out what the agent
//! does, so a person at work elsewhere sees at a glance when Sid is busy, waits for them or is done (owner, 12-19:
//! "a floating HutchPet like in Codex"). The `hutchpet` crate holds the clips and which one plays when; this module
//! keeps the window, and `want.rs` reads the agent.
//!
//! Settings > Appearance shows or hides it and picks who plays it and how big it stands (the frontmost browser
//! window's profile decides). A press brings Sid forward with the agent's panel open, a drag moves it, a right press
//! opens its menu (`chrome::popup::native::hutchpet`), which changes the same preferences and can hide it. It only
//! reads the missions of the browser windows through the harness's board: nothing here changes what the agent does.

mod place;
mod view;
mod want;

use std::time::Duration;

use browser_core::{HutchPetPreferences, PetCharacter, PetSize};
use gpui::{
    App, AppContext as _, Context, Global, Pixels, Point, Timer, Window,
    WindowBackgroundAppearance, WindowBounds, WindowHandle, WindowKind, WindowOptions,
};

use crate::window::BrowserWindow;
use view::PetView;

/// How often the app looks at the agent and at the setting.
const LOOK_EVERY: Duration = Duration::from_millis(250);
/// The HutchPet's card in Settings, with its row lit.
const SETTINGS: &str = "sid://settings/appearance?find=HutchPet";

/// What the app keeps for the sloth.
#[derive(Default)]
struct PetState {
    window: Option<WindowHandle<PetView>>,
    /// Where the person left it, so that it comes back there.
    origin: Option<Point<Pixels>>,
    /// The open window's height, in points.
    height: f32,
}

impl Global for PetState {}

/// What the browser windows say: whether to show the sloth, who plays it and how big, what the agent calls for, and
/// the window a press brings forward (and the menu's entries change).
pub(super) struct Reading {
    pub shown: bool,
    pub character: PetCharacter,
    pub size: PetSize,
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
    let height = place::height(reading.size);
    resize(height, cx);
    let open = cx.default_global::<PetState>().window;
    let Some(window) = open.or_else(|| open_window(character, height, cx)) else {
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

/// Gives the open window the size the preferences ask for, its feet where they stand; where Sid cannot change a
/// window's frame, it closes it, to open again at the new size.
fn resize(height: f32, cx: &mut App) {
    let state = cx.default_global::<PetState>();
    let Some(window) = state.window.filter(|_| state.height != height) else {
        return;
    };
    let resized = window
        .update(cx, |_, window, _| place::resize(window, height))
        .unwrap_or(false);
    if resized {
        cx.default_global::<PetState>().height = height;
    } else {
        close(cx);
    }
}

fn open_window(
    character: hutchpet::Character,
    height: f32,
    cx: &mut App,
) -> Option<WindowHandle<PetView>> {
    let origin = cx.default_global::<PetState>().origin;
    let bounds = place::bounds(origin, height, cx);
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
    let state = cx.default_global::<PetState>();
    state.window = Some(window);
    state.height = height;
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

/// Brings Sid forward with the agent's panel open in `browser`: what a press on the sloth does, and its menu's first
/// entry.
pub(crate) fn open_agent(
    browser: &mut BrowserWindow,
    window: &mut Window,
    cx: &mut Context<BrowserWindow>,
) {
    cx.activate(true);
    super::front::bring_to_front(window);
    if !browser.sidebar.open {
        browser.toggle_agent(window, cx);
    }
}

/// Brings Sid forward on the HutchPet's card in Settings > Appearance.
#[cfg_attr(not(target_os = "macos"), allow(dead_code))]
pub(crate) fn open_settings(
    browser: &mut BrowserWindow,
    window: &mut Window,
    cx: &mut Context<BrowserWindow>,
) {
    cx.activate(true);
    super::front::bring_to_front(window);
    browser.show_browser(window, cx);
    browser.open_builtin(SETTINGS, window, cx);
}

/// Changes the HutchPet's preferences in `browser`'s profile, as Settings does; the sloth follows at its next look.
#[cfg_attr(not(target_os = "macos"), allow(dead_code))]
pub(crate) fn change(
    browser: &mut BrowserWindow,
    cx: &mut Context<BrowserWindow>,
    change: impl FnOnce(&mut HutchPetPreferences),
) {
    change(&mut browser.profile.preferences.hutchpet);
    browser.save_profile();
    browser.publish_internal_pages(cx);
    cx.notify();
}

/// Makes the sloth dance, when it is shown.
#[cfg_attr(not(target_os = "macos"), allow(dead_code))]
pub(crate) fn dance(cx: &mut App) {
    if let Some(window) = cx.default_global::<PetState>().window {
        window.update(cx, |view, _, cx| view.dance(cx)).ok();
    }
}

/// Puts the sloth back where it first stood, at the bottom right of the main screen, and forgets where it was left.
#[cfg_attr(not(target_os = "macos"), allow(dead_code))]
pub(crate) fn put_back(cx: &mut App) {
    let state = cx.default_global::<PetState>();
    state.origin = None;
    let (window, height) = (state.window, state.height);
    let Some(window) = window else {
        return;
    };
    let bounds = place::bounds(None, height, cx);
    let moved = window
        .update(cx, |_, window, _| place::set_bounds(window, bounds))
        .unwrap_or(false);
    if !moved {
        // Opened again at the next look, where it first stood.
        close(cx);
        cx.default_global::<PetState>().origin = None;
    }
}
