//! GPUI on Windows ends its event loop when its last window closes, so while background
//! apps is on, Sid keeps one hidden window open.

use gpui::{
    App, AppContext as _, Bounds, Context, Empty, Global, IntoElement, Render, Window,
    WindowBounds, WindowHandle, WindowKind, WindowOptions, px, size,
};

use crate::app::{Profiles, RuntimeSettings};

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

fn update(cx: &mut App) {
    let wanted = cx
        .global::<RuntimeSettings>()
        .preferences()
        .background_apps
        && !cx.global::<Profiles>().runtime.is_quitting();
    let open = cx.windows();
    let current = cx
        .global::<Keeper>()
        .0
        .filter(|window| open.contains(&(*window).into()));
    match (wanted, current) {
        (true, None) => {
            let options = WindowOptions {
                window_bounds: Some(WindowBounds::Windowed(Bounds::centered(
                    None,
                    size(px(1.), px(1.)),
                    cx,
                ))),
                titlebar: None,
                focus: false,
                show: false,
                kind: WindowKind::PopUp,
                is_movable: false,
                is_resizable: false,
                is_minimizable: false,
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
