//! Ask Sid from any app (macOS), as Edge, Dia, Aside and Comet do. Keys of the whole system open a
//! small box over whatever app is in front; a question typed there goes to the agent panel of
//! Sid's frontmost browser window exactly as one typed in its address bar and sent with Ask does
//! (`BrowserWindow::ask_from_address`), and the box shows the answer when it comes, or says that
//! Sid waits for the person in the panel. The browser window stays where it is, behind the app in
//! front, until the person opens it from the box.
//!
//! The keys are the profile's choice in Settings > Accessibility (⌥⇧Space at first), taken from
//! the frontmost browser window, whichever of Sid's windows or a page's has the keyboard; they work
//! while Sid runs. Nothing here changes what the agent does:
//! the box reads the panel's chat (`Sidebar::glance`) and nothing else.

#[cfg(target_os = "macos")]
mod hotkey;
mod parts;
mod view;

use browser_core::AskAnywhere;
use gpui::{AnyWindowHandle, App, Global, WindowHandle};

use crate::window::BrowserWindow;

pub(crate) use view::AskBox;

/// What the app keeps for the box and its keys.
#[derive(Default)]
struct AskAnywhereState {
    /// The keys that are Sid's now.
    keys: Option<AskAnywhere>,
    /// The keys the system refused last, which the person was told of once.
    refused: Option<AskAnywhere>,
    /// The box, while it is up.
    open: Option<WindowHandle<AskBox>>,
}

impl Global for AskAnywhereState {}

/// A browser window wants these keys (off when its profile uses no AI). They are made Sid's when
/// they change and the window is the frontmost browser window; a window behind has no say.
pub(crate) fn want(keys: AskAnywhere, window: AnyWindowHandle, cx: &mut App) {
    #[cfg(target_os = "macos")]
    {
        let state = cx.default_global::<AskAnywhereState>();
        if state.keys == Some(keys) || state.refused == Some(keys) {
            return;
        }
        // Only now, when the keys would change, is it worth asking which window is in front.
        let front = cx
            .window_stack()
            .unwrap_or_else(|| cx.windows())
            .into_iter()
            .find(|handle| handle.downcast::<BrowserWindow>().is_some());
        if front.is_some_and(|front| front.window_id() != window.window_id()) {
            return;
        }
        let state = cx.default_global::<AskAnywhereState>();
        if hotkey::register(keys) {
            state.keys = Some(keys);
            state.refused = None;
        } else {
            state.keys = None;
            state.refused = Some(keys);
            crate::app::notifications::show(
                "Sid",
                crate::locale::t("These keys are taken"),
                &crate::locale::phrase(
                    "Another app uses {}. Choose other keys in Settings > Accessibility.",
                    &[&keys.label()],
                ),
                None,
            );
        }
    }
    #[cfg(not(target_os = "macos"))]
    let _ = (keys, window, cx);
}

/// Whether the keys were pressed since the app's loop last asked: it then calls `toggle`.
pub(crate) fn pressed() -> bool {
    #[cfg(target_os = "macos")]
    {
        hotkey::take_press()
    }
    #[cfg(not(target_os = "macos"))]
    false
}

/// Opens the box, or closes it when it is up.
pub(crate) fn toggle(cx: &mut App) {
    if let Some(open) = cx.default_global::<AskAnywhereState>().open.take()
        && open
            .update(cx, |_, window, _| window.remove_window())
            .is_ok()
    {
        return;
    }
    match view::open(cx) {
        Ok(handle) => cx.default_global::<AskAnywhereState>().open = Some(handle),
        Err(error) => eprintln!("Sid: the box to ask from any app could not open: {error}"),
    }
}

/// Sid's browser window to ask in: the frontmost that may use the agent (not private, not a web
/// app's window, AI on).
fn target(cx: &mut App) -> Option<WindowHandle<BrowserWindow>> {
    let windows = cx.window_stack().unwrap_or_else(|| cx.windows());
    windows
        .into_iter()
        .filter_map(|handle| handle.downcast::<BrowserWindow>())
        .find(|handle| {
            handle
                .update(cx, |browser, _, _| browser.takes_questions_from_anywhere())
                .unwrap_or(false)
        })
}
