//! Windows' caption buttons (minimize, maximize, close) at the top right of a window whose chrome
//! runs up into the title bar: the room the chrome leaves them, and the colour they stand on. Where
//! the system keeps its own title bar there is no room to leave. The buttons themselves are the
//! system's to draw and to follow (`third_party/gpui/SID-PATCH.md`).

use design_tokens::{agent, pane};
use gpui::{AnyElement, Div, IntoElement, Window, div, prelude::*, px, rgb};

use crate::{
    chrome::{BarLayout, drag_handle, tabs::horizontal_height},
    toolbar,
};

/// What the buttons take of the window's top right corner, and what of its top is not seen, in
/// logical pixels.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub(super) struct Room {
    pub(super) width: f32,
    /// How far the buttons reach down into what is seen of the window.
    pub(super) height: f32,
    /// How much of the window's top lies above the screen, as a maximized window's does.
    pub(super) hidden: f32,
}

pub(super) fn room(window: &Window) -> Room {
    if !window.is_fullscreen()
        && let Ok(handle) = crate::app::hwnd::of(window)
        && let Ok(Some(buttons)) = platform_windows::caption::buttons(handle)
    {
        let scale = window.scale_factor();
        return Room {
            width: buttons.width as f32 / scale,
            height: buttons.height.saturating_sub(buttons.hidden) as f32 / scale,
            hidden: buttons.hidden as f32 / scale,
        };
    }
    Room::default()
}

/// Has the system draw what is under the buttons in `color`, which the chrome beside them has.
pub(super) fn paint(window: &Window, color: u32, dark: bool) {
    use std::{cell::RefCell, collections::HashMap};

    use gpui::{WindowAppearance, WindowId};

    thread_local! {
        // What each window was last painted: the system is asked only for a change. Its own
        // theme is part of it, since GPUI sets the buttons to it when it changes.
        static PAINTED: RefCell<HashMap<WindowId, (u32, bool, WindowAppearance)>> =
            RefCell::default();
    }
    let id = window.window_handle().window_id();
    let look = (color, dark, window.appearance());
    if PAINTED.with_borrow(|painted| painted.get(&id) == Some(&look)) {
        return;
    }
    let Ok(handle) = crate::app::hwnd::of(window) else {
        return;
    };
    match platform_windows::caption::set_colors(handle, color, dark) {
        Ok(()) => {
            PAINTED.with_borrow_mut(|painted| painted.insert(id, look));
        }
        Err(error) => engine_cef::diagnostic("window", &format!("caption: {error}")),
    }
}

/// `row`, at the top of the window, ending `width` short of its right end, where the buttons are.
pub(super) fn clear_of(width: f32, row: impl IntoElement) -> AnyElement {
    if width <= 0. {
        return row.into_any_element();
    }
    div()
        .flex_none()
        .w_full()
        .pr(px(width))
        .child(row)
        .into_any_element()
}

/// `content`, which hangs from the window's top, lower by `by`: what of a maximized window is above
/// the screen.
pub(super) fn lowered(by: f32, content: impl IntoElement) -> Div {
    div()
        .absolute()
        .top(px(by))
        .left_0()
        .right_0()
        .bottom_0()
        .child(content)
}

/// `root`, the whole of the window, clear of the `hidden` part of it above the screen, and under the
/// strip of tabs with the plane, `surf`, that everything else stands on. As Chrome's does, the plane
/// runs the window's whole width and is round at its top corners: the toolbar is on it, and the page
/// and the agent's panel are two cards on it.
pub(super) fn on_plane(root: Div, hidden: f32, layout: BarLayout, surf: u32) -> Div {
    let root = root.pt(px(hidden));
    if layout != BarLayout::Strip {
        return root;
    }
    root.child(
        div()
            .absolute()
            .top(px(hidden + horizontal_height()))
            .left_0()
            .right_0()
            .bottom_0()
            .rounded_t(pane::RADIUS)
            .bg(rgb(surf)),
    )
}

/// How far down the agent's panel begins at the window's right edge, under buttons that reach
/// `buttons` down. Its card has a room round it. Under the strip of tabs the panel begins with the
/// plane (`on_plane`), so the card is as far from the plane's top as from the window's edge. Under
/// the toolbar there is no plane, and the card stands level with the page.
fn panel_top(buttons: f32, layout: BarLayout) -> f32 {
    if buttons <= 0. {
        return 0.;
    }
    buttons.max(match layout {
        BarLayout::Strip => horizontal_height(),
        BarLayout::Side | BarLayout::Row => toolbar::HEIGHT - f32::from(agent::ROOM),
    })
}

/// The agent's panel, `width` wide and the height of the window at its right edge, moved down under
/// the buttons, which reach `buttons` down. The room above it moves the window.
pub(super) fn under_buttons(buttons: f32, layout: BarLayout, width: f32, panel: Div) -> Div {
    let height = panel_top(buttons, layout);
    if height <= 0. {
        return panel;
    }
    div()
        .flex_none()
        .w(px(width))
        .flex()
        .flex_col()
        .child(drag_handle().flex_none().w_full().h(px(height)))
        .child(div().flex_1().min_h_0().flex().child(panel))
}

/// A screen that fills the window with `content`, on `color`: under a strip that reaches to the
/// buttons' bottom and moves the window, so that nothing of the screen's lies under them.
pub(super) fn below(window: &Window, color: u32, dark: bool, content: AnyElement) -> AnyElement {
    paint(window, color, dark);
    let room = room(window);
    let height = room.hidden + room.height;
    if height <= 0. {
        return content;
    }
    div()
        .size_full()
        .flex()
        .flex_col()
        .bg(rgb(color))
        .child(drag_handle().flex_none().w_full().h(px(height)))
        .child(div().flex_1().min_h_0().child(content))
        .into_any_element()
}

#[cfg(test)]
mod tests {
    use super::{BarLayout, agent, panel_top};

    /// The panel's card has its room to the top of the plane under the strip of tabs, and begins
    /// where the page does under the toolbar. Buttons taller than that keep their room, and where
    /// the system has its own title bar the panel is the window's height.
    #[test]
    fn the_agents_card_stands_on_the_plane_or_level_with_the_page() {
        let card = |buttons, layout| panel_top(buttons, layout) + f32::from(agent::ROOM);
        assert_eq!(card(28.8, BarLayout::Strip), 58.);
        assert_eq!(card(28.8, BarLayout::Side), 48.);
        assert_eq!(card(28.8, BarLayout::Row), 48.);
        assert_eq!(panel_top(60., BarLayout::Strip), 60.);
        assert_eq!(panel_top(0., BarLayout::Strip), 0.);
    }

    /// A web page hands the Alt or F10 it does not use to the window GPUI runs. Left to the system
    /// it hangs Sid in a menu mode (`third_party/gpui/SID-PATCH.md`). GPUI's own tests cannot run
    /// here, so its patch is checked from this side.
    #[test]
    fn a_pages_unused_alt_opens_no_menu_mode() {
        let events = include_str!("../../../../third_party/gpui/src/platform/windows/events.rs");
        assert!(events.contains("WM_SYSCOMMAND => self.handle_system_command(wparam, lparam),"));
        assert!(events.contains("(handled || lparam.0 != VK_SPACE.0 as isize).then_some(0)"));
    }

    /// Chromium's loop translates what it takes off the thread's queue, so GPUI's does too and its
    /// key handler never does: a key types once, whichever loop takes it.
    #[test]
    fn a_key_is_translated_by_the_loop_that_takes_it() {
        let platform = include_str!("../../../../third_party/gpui/src/platform/windows/platform.rs");
        let events = include_str!("../../../../third_party/gpui/src/platform/windows/events.rs");
        assert!(platform.contains("_ = TranslateMessage(&msg);"));
        assert!(!events.contains("TranslateMessage(&msg)"));
        assert!(events.contains("drop_typed_characters(handle);"));
    }
}
