//! A guide that floats under System Settings while Sid asks to be let into one of its privacy lists, the way Codex,
//! Grok and Aside guide it: a card with Sid's icon, to drag into the list. System Settings opens at the list, the card
//! stands under its window and follows it, and once System Settings takes Sid the card says what is left (the switch,
//! Quit & Reopen). It goes when the person closes it, when System Settings closes, or after a long while.
//!
//! Only a list that takes a dropped app has a card (Full Disk Access). For any other pane, and when Sid does not run
//! from its app bundle (a bare build), System Settings just opens at the pane, as before.

#[cfg(target_os = "macos")]
mod drag;
#[cfg(target_os = "macos")]
mod macos;
#[cfg(any(target_os = "macos", test))]
mod place;
#[cfg(test)]
mod tests;
#[cfg(target_os = "macos")]
mod view;

use gpui::App;

use crate::{app::system_pane::SystemPane, locale::t};

/// What Sid asks for and why, as the card says it. Its words are given in the language of Sid's screens (`t`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[cfg_attr(not(target_os = "macos"), allow(dead_code))]
pub(crate) struct Ask {
    pub pane: SystemPane,
    /// Why Sid asks, in a sentence.
    pub why: &'static str,
    /// What happens once Sid is let in and opened again, in a sentence.
    pub then: &'static str,
}

/// Opens System Settings at the pane of `ask` and, where its list takes a dropped app, the guide under it.
pub(crate) fn show(ask: Ask, cx: &mut App) {
    let Some(address) = ask.pane.address() else {
        return;
    };
    cx.open_url(address);
    #[cfg(target_os = "macos")]
    if ask.pane.takes_dropped_apps()
        && let Some(bundle) = macos::app_bundle()
    {
        follow::open(ask, bundle, cx);
    }
}

/// The card's title for `pane`.
#[cfg_attr(not(target_os = "macos"), allow(dead_code))]
fn title(pane: SystemPane) -> &'static str {
    match pane {
        SystemPane::FullDiskAccess => t("Turn on Full Disk Access"),
        _ => t("Allow Sid in System Settings"),
    }
}

#[cfg(target_os = "macos")]
mod follow {
    use std::{
        path::PathBuf,
        time::{Duration, Instant},
    };

    use gpui::{
        App, AppContext as _, Bounds, Global, Timer, WindowBackgroundAppearance, WindowBounds,
        WindowHandle, WindowKind, WindowOptions, point, px, size,
    };

    use super::{Ask, drag, macos, place, view::GuideView};

    /// How often the card looks for System Settings' window and follows it.
    const FOLLOW_EVERY: Duration = Duration::from_millis(40);
    /// How long System Settings may take to show its window before the guide gives up.
    const WAIT_FOR_SETTINGS: Duration = Duration::from_secs(20);
    /// Looks in a row without System Settings' window (a pane changing, a sheet) before the guide takes it as closed:
    /// about a second and a half.
    const GONE_AFTER: u32 = 36;
    /// The guide goes on its own after this long.
    const LONGEST: Duration = Duration::from_secs(15 * 60);

    /// The guide's window, while it is open.
    #[derive(Default)]
    struct GuideState {
        window: Option<WindowHandle<GuideView>>,
    }

    impl Global for GuideState {}

    /// Opens the card, or asks again in the open one.
    pub(super) fn open(ask: Ask, bundle: PathBuf, cx: &mut App) {
        if let Some(window) = cx.default_global::<GuideState>().window
            && window.update(cx, |view, _, cx| view.ask(ask, cx)).is_ok()
        {
            return;
        }
        let (width, height) = place::window_size();
        let areas = macos::free_areas();
        let card = macos::settings_window()
            .and_then(|settings| {
                place::screen_of(settings, &areas)
                    .map(|screen| place::card_origin(settings, screen))
            })
            .or_else(|| areas.first().map(|screen| place::card_waiting(*screen)))
            .unwrap_or((200., 200.));
        let (x, y) = place::window_origin(card);
        let options = WindowOptions {
            window_bounds: Some(WindowBounds::Windowed(Bounds::new(
                point(px(x as f32), px(y as f32)),
                size(px(width as f32), px(height as f32)),
            ))),
            titlebar: None,
            // Over System Settings, never taking the keys or bringing Sid forward by being there.
            focus: false,
            show: true,
            kind: WindowKind::PopUp,
            is_movable: false,
            is_resizable: false,
            is_minimizable: false,
            window_background: WindowBackgroundAppearance::Transparent,
            ..Default::default()
        };
        let Ok(window) = cx.open_window(options, |window, cx| {
            macos::dress(window);
            cx.new(|cx| GuideView::new(ask, bundle, window, cx))
        }) else {
            return;
        };
        cx.default_global::<GuideState>().window = Some(window);
        let opened = Instant::now();
        cx.spawn(async move |cx| {
            let mut looks = Looks::default();
            loop {
                Timer::after(FOLLOW_EVERY).await;
                let stays = cx.update(|cx| look(window, &mut looks, opened, cx));
                if !stays.unwrap_or(false) {
                    break;
                }
            }
        })
        .detach();
    }

    /// What the looks so far found.
    #[derive(Default)]
    struct Looks {
        /// System Settings' window was there once.
        seen: bool,
        /// Looks in a row without it.
        gone: u32,
    }

    /// One look: follows System Settings' window, hears how a drag ended, and says whether the guide stays.
    fn look(
        window: WindowHandle<GuideView>,
        looks: &mut Looks,
        opened: Instant,
        cx: &mut App,
    ) -> bool {
        let settings = macos::settings_window();
        if settings.is_some() {
            looks.seen = true;
            looks.gone = 0;
        } else {
            looks.gone += 1;
        }
        let waited = if looks.seen {
            looks.gone < GONE_AFTER
        } else {
            opened.elapsed() < WAIT_FOR_SETTINGS
        };
        // Not while Sid's icon is carried (the drag ends on the panel), and never past the longest while.
        let stays = opened.elapsed() < LONGEST && (drag::dragging() || waited);
        let outcome = drag::take_outcome();
        let in_front = settings.is_some() && macos::settings_in_front();
        let alive = window
            .update(cx, |view, window, cx| {
                if let Some(taken) = outcome {
                    view.drag_ended(taken, cx);
                }
                if !stays {
                    window.remove_window();
                    return;
                }
                if let Some(settings) = settings
                    && let Some(screen) = place::screen_of(settings, &macos::free_areas())
                {
                    macos::move_to(
                        window,
                        place::window_origin(place::card_origin(settings, screen)),
                    );
                }
                // The card goes with System Settings: off the screen while another app (the password prompt
                // among them) is in front.
                macos::set_shown(window, in_front);
            })
            .is_ok();
        if alive && stays {
            return true;
        }
        drag::forget_panel();
        let state = cx.default_global::<GuideState>();
        if state
            .window
            .is_some_and(|open| open.window_id() == window.window_id())
        {
            state.window = None;
        }
        false
    }
}
