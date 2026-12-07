//! GPUI ends its event loop when its last window closes on Windows, X11 and Wayland, so while
//! background apps is on, Sid keeps one hidden window open and the notification-area icon
//! (`app/tray.rs`) is the way back. On Linux the window exists only where an icon can be shown:
//! without one the last window still quits Sid.

use gpui::{
    App, AppContext as _, Bounds, Context, Empty, Global, IntoElement, Render, Window,
    WindowBackgroundAppearance, WindowBounds, WindowHandle, WindowKind, WindowOptions, point, px,
    size,
};

use crate::app::RuntimeSettings;

struct Keeper(Option<WindowHandle<Hidden>>);

impl Global for Keeper {}

struct Hidden;

impl Render for Hidden {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        Empty
    }
}

/// Follows the background apps preference for the rest of the run.
pub(crate) fn keep_running(cx: &mut App) {
    cx.set_global(Keeper(None));
    update(cx);
    cx.observe_global::<RuntimeSettings>(update).detach();
}

/// Where the hidden window sits: a pixel in the middle of the screen on Windows, where `show:
/// false` keeps it unmapped; far off the screen on Linux, where GPUI maps every window.
fn bounds(cx: &App) -> Bounds<gpui::Pixels> {
    if cfg!(target_os = "linux") {
        Bounds::new(point(px(-32_000.), px(-32_000.)), size(px(1.), px(1.)))
    } else {
        Bounds::centered(None, size(px(1.), px(1.)), cx)
    }
}

fn update(cx: &mut App) {
    let wanted = crate::app::tray::wanted(cx);
    let open = cx.windows();
    let current = cx
        .global::<Keeper>()
        .0
        .filter(|window| open.contains(&(*window).into()));
    match (wanted, current) {
        (true, None) => {
            let options = WindowOptions {
                window_bounds: Some(WindowBounds::Windowed(bounds(cx))),
                titlebar: None,
                focus: false,
                show: false,
                kind: WindowKind::PopUp,
                is_movable: false,
                is_resizable: false,
                is_minimizable: false,
                window_background: WindowBackgroundAppearance::Transparent,
                // The desktop file's id: what the window list and the taskbar group it under.
                app_id: crate::app::linux_app_id(),
                ..Default::default()
            };
            match cx.open_window(options, |_, cx| cx.new(|_| Hidden)) {
                Ok(window) => cx.global_mut::<Keeper>().0 = Some(window),
                Err(error) => eprintln!("Sid: could not keep running in the background: {error}"),
            }
        }
        (false, Some(window)) => {
            cx.global_mut::<Keeper>().0 = None;
            let _ = window.update(cx, |_, window, _| window.remove_window());
        }
        _ => {}
    }
}
