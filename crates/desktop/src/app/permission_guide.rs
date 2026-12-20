//! A guide that floats under System Settings while Sid asks to be let into one of its privacy lists, the way Codex,
//! Grok and Aside guide it. System Settings opens at the list, and a card with Sid's icon stands under its window and
//! follows it. A list with a + (Full Disk Access) takes Sid's icon dragged from the card; a list with only switches
//! (the camera, the microphone, speech recognition) takes no app dropped on it, as macOS lists there only the apps
//! that asked it, so the card points at Sid's switch and turns when macOS says the switch is on. Once Sid is in, the
//! card says what is left (Quit & Reopen, another list). It goes when the person closes it, when System Settings
//! closes, or after a long while.
//!
//! macOS is asked first while it never has been: its own question puts Sid in a list with switches, and an answer
//! there needs no System Settings. For any other pane, and when Sid does not run from its app bundle (a bare build),
//! System Settings just opens at the pane, as before.

#[cfg(target_os = "macos")]
mod access;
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
    /// What happens once Sid is let in, in a sentence.
    pub then: &'static str,
}

impl Ask {
    /// The card for `pane` when Sid asks for it for itself: a button in Settings, a site that was let use it, voice
    /// input.
    pub(crate) fn of(pane: SystemPane) -> Self {
        let (why, then) = match pane {
            SystemPane::Camera => (
                t("Sites you allow use the camera through Sid."),
                t("Sites you allow can use the camera now. Reload a page that asked for it."),
            ),
            SystemPane::Microphone => (
                t("Voice input and the sites you allow use the microphone through Sid."),
                t(
                    "Voice input and the sites you allow can use the microphone now. Reload a page that asked for it.",
                ),
            ),
            SystemPane::SpeechRecognition => (
                t("Voice input turns what you say into text with it."),
                t("Press the microphone button again to talk."),
            ),
            SystemPane::FullDiskAccess => (
                t("Sid needs it to bring Chrome’s bookmarks, history and extensions."),
                t("Chrome’s data comes along when Sid opens again."),
            ),
            SystemPane::Captions | SystemPane::Trackpad | SystemPane::Accessibility => ("", ""),
        };
        Self { pane, why, then }
    }
}

/// What macOS says about Sid and a privacy list with switches.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Access {
    /// macOS has not asked yet, so Sid is not in the list.
    Unasked,
    /// The person turned it down: Sid is in the list with its switch off.
    Denied,
    /// A profile or a parental control keeps it off; the switch cannot be turned on.
    Restricted,
    Allowed,
}

/// What macOS says about Sid and `pane`'s list, where it says (the lists with switches, on macOS). An answer can be a
/// couple of seconds old, as the screens that draw it ask often.
pub(crate) fn access(pane: SystemPane) -> Option<Access> {
    #[cfg(target_os = "macos")]
    return access::kept(pane);
    #[cfg(not(target_os = "macos"))]
    {
        let _ = pane;
        None
    }
}

/// Settings' button for `pane`: asks macOS while it never has (its question puts Sid in the list), guides Sid into
/// the list while it is kept out, and otherwise just opens System Settings at the pane, where Sid can be turned off.
pub(crate) fn open(pane: SystemPane, cx: &mut App) {
    #[cfg(target_os = "macos")]
    access::forget();
    let access = access(pane);
    if access == Some(Access::Unasked) && ask_macos(pane, cx) {
        return;
    }
    if pane.entry().is_some() && !matches!(access, Some(Access::Allowed | Access::Restricted)) {
        show(Ask::of(pane), cx);
    } else if let Some(address) = pane.address() {
        cx.open_url(address);
    }
}

/// Guides Sid into each of `panes`' lists that macOS keeps it out of, one after the other: a site was let use the
/// camera, or voice input was turned down. Whether a card shows.
pub(crate) fn guide_denied(panes: &[SystemPane], cx: &mut App) -> bool {
    #[cfg(target_os = "macos")]
    access::forget();
    let mut asks = panes
        .iter()
        .filter(|pane| access(**pane) == Some(Access::Denied))
        .map(|pane| Ask::of(*pane));
    let Some(first) = asks.next() else {
        return false;
    };
    show_then(first, asks.collect(), cx)
}

/// Opens System Settings at the pane of `ask` and, for a privacy list, the guide under it. Whether a card shows.
pub(crate) fn show(ask: Ask, cx: &mut App) -> bool {
    show_then(ask, Vec::new(), cx)
}

/// As `show`, with the lists to guide Sid into after this one.
fn show_then(ask: Ask, next: Vec<Ask>, cx: &mut App) -> bool {
    let Some(address) = ask.pane.address() else {
        return false;
    };
    cx.open_url(address);
    #[cfg(target_os = "macos")]
    if ask.pane.entry().is_some()
        && let Some(bundle) = macos::app_bundle()
    {
        follow::open(ask, next, bundle, cx);
        return true;
    }
    let _ = next;
    false
}

/// Asks macOS for `pane` the first time and, once it has the answer, draws Sid's windows again, so a button that
/// said "Allow" says what is left. False when macOS cannot be asked.
fn ask_macos(pane: SystemPane, cx: &mut App) -> bool {
    #[cfg(target_os = "macos")]
    if access::request(pane) {
        cx.spawn(async move |cx| {
            let asked = std::time::Instant::now();
            while asked.elapsed() < std::time::Duration::from_secs(120) {
                gpui::Timer::after(std::time::Duration::from_millis(300)).await;
                if access::now(pane) != Some(Access::Unasked) {
                    access::forget();
                    let _ = cx.update(|cx| cx.refresh_windows());
                    break;
                }
            }
        })
        .detach();
        return true;
    }
    let _ = (pane, cx);
    false
}

/// The card's title for `pane`.
#[cfg_attr(not(target_os = "macos"), allow(dead_code))]
fn title(pane: SystemPane) -> &'static str {
    match pane {
        SystemPane::FullDiskAccess => t("Turn on Full Disk Access"),
        SystemPane::Camera => t("Turn on camera access"),
        SystemPane::Microphone => t("Turn on microphone access"),
        SystemPane::SpeechRecognition => t("Turn on speech recognition"),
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

    use super::{Access, Ask, access, drag, macos, place, view::GuideView};

    /// How often the card looks for System Settings' window and follows it.
    const FOLLOW_EVERY: Duration = Duration::from_millis(40);
    /// How long System Settings may take to show its window before the guide gives up.
    const WAIT_FOR_SETTINGS: Duration = Duration::from_secs(20);
    /// Looks in a row without System Settings' window (a pane changing, a sheet) before the guide takes it as closed:
    /// about a second and a half.
    const GONE_AFTER: u32 = 36;
    /// The guide goes on its own after this long.
    const LONGEST: Duration = Duration::from_secs(15 * 60);
    /// Looks between two questions to macOS about the switch the card points at: about every 400 ms.
    const SWITCH_EVERY: u32 = 10;

    /// The guide's window, while it is open.
    #[derive(Default)]
    struct GuideState {
        window: Option<WindowHandle<GuideView>>,
    }

    impl Global for GuideState {}

    /// Opens the card, or asks again in the open one; `next` are the lists to guide Sid into after this one.
    pub(super) fn open(ask: Ask, next: Vec<Ask>, bundle: PathBuf, cx: &mut App) {
        let again = next.clone();
        if let Some(window) = cx.default_global::<GuideState>().window
            && window
                .update(cx, |view, _, cx| view.ask(ask, again, cx))
                .is_ok()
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
            cx.new(|cx| GuideView::new(ask, next, bundle, window, cx))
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
        /// Looks so far.
        count: u32,
    }

    /// One look: follows System Settings' window, hears how a drag ended or whether the switch the card points at is
    /// on, and says whether the guide stays.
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
        looks.count = looks.count.wrapping_add(1);
        let ask_switch = looks.count.is_multiple_of(SWITCH_EVERY);
        let alive = window
            .update(cx, |view, window, cx| {
                if let Some(taken) = outcome {
                    view.drag_ended(taken, cx);
                }
                if ask_switch
                    && let Some(pane) = view.watched()
                    && access::now(pane) == Some(Access::Allowed)
                {
                    view.granted(cx);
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
