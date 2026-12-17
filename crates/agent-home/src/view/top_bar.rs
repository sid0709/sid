//! The top bar: the toggles of Today and Missions at its ends, Sid's name, the switch between the agent and the
//! browser, what does not move (Calm) and Dark, and the profile. Sid's name and the room between the switch and its
//! neighbours move the window when dragged, as a title bar does (`AgentHome::moves_window`).

use crate::named::Named as _;
use gpui::{
    Context, Div, FontWeight, IntoElement, MouseButton, MouseDownEvent, Window, WindowControlArea,
    div, prelude::*, px,
};

use crate::{
    AgentHome,
    assets::{mark, sf_icon},
    profile,
    theme::{SfTheme, clear},
};
use sid_harness::mission::board::Standing;

pub(super) fn render(
    home: &AgentHome,
    width: f32,
    theme: SfTheme,
    window: &Window,
    cx: &Context<AgentHome>,
) -> Div {
    // Beside the window's own buttons on a Mac.
    let inset = if cfg!(target_os = "macos") && !window.is_fullscreen() {
        66.0
    } else {
        0.0
    };
    let waits = home
        .missions
        .iter()
        .any(|mission| mission.card.standing == Standing::NeedsYou);
    // On Windows the system moves the window by these; on a Mac the window does, when told of the press.
    let press = || {
        cx.listener(|home, event: &MouseDownEvent, window, cx| home.press_window(event, window, cx))
    };
    let drag = |name: &'static str| {
        div()
            .named(move || name.into())
            .flex_1()
            .h_full()
            .window_control_area(WindowControlArea::Drag)
            .on_mouse_down(MouseButton::Left, press())
    };
    div()
        .relative()
        .w_full()
        .h(px(64.))
        .flex_none()
        .flex()
        .items_center()
        .gap(px(10.))
        .pl(px(20. + inset))
        .pr(px(20.))
        .child(toggle(
            "fa-today",
            "panel-l",
            home.left.is_open(),
            !home.left.is_open() && home.day_needs() > 0,
            theme,
            cx.listener(|home, _, _, cx| home.toggle_left(cx)),
        ))
        .child(
            div()
                .h_full()
                .flex()
                .items_center()
                .gap(px(9.))
                .named(|| "fa-drag-name".into())
                .window_control_area(WindowControlArea::Drag)
                .on_mouse_down(MouseButton::Left, press())
                .child(mark(22., theme.ink))
                .child(
                    div()
                        .text_size(px(17.))
                        .font_weight(FontWeight::SEMIBOLD)
                        .child("Sid"),
                )
                .when(width >= 1100., |brand| {
                    brand.child(
                        div()
                            .text_size(px(13.))
                            .text_color(theme.ink3)
                            .whitespace_nowrap()
                            .child("your slow-living agent"),
                    )
                }),
        )
        .child(drag("fa-drag-left"))
        .child(view_switch(theme, cx))
        .child(drag("fa-drag-right"))
        .child(
            div()
                .flex_none()
                .flex()
                .items_center()
                .gap(px(2.))
                .p(px(3.))
                .rounded_full()
                .bg(theme.glass)
                .border_1()
                .border_color(theme.brd)
                .child(mood(
                    "fa-calm",
                    "calm",
                    home.calm,
                    theme,
                    cx.listener(|home, _, _, cx| home.toggle_calm(cx)),
                ))
                .child(mood(
                    "fa-dark",
                    "moon",
                    home.dark,
                    theme,
                    cx.listener(|home, _, _, cx| home.toggle_dark(cx)),
                )),
        )
        .when_some(home.profile(cx), |bar, badge| {
            bar.child(profile::render(&badge, width >= 1100., theme, cx))
        })
        .child(toggle(
            "fa-missions",
            "panel-r",
            home.right.is_open(),
            !home.right.is_open() && waits,
            theme,
            cx.listener(|home, _, _, cx| home.toggle_right(cx)),
        ))
}

/// The switch between the two views of the window: the agent, which this is, and the browser.
fn view_switch(theme: SfTheme, cx: &Context<AgentHome>) -> Div {
    let side = |words: &'static str, on: bool| {
        div()
            .h(px(32.))
            .px(px(16.))
            .rounded_full()
            .flex()
            .items_center()
            .text_size(px(13.5))
            .font_weight(if on {
                FontWeight::SEMIBOLD
            } else {
                FontWeight::MEDIUM
            })
            .text_color(if on { theme.ink } else { theme.ink2 })
            .when(on, |side| side.bg(theme.card))
            .child(words)
    };
    div()
        .flex_none()
        .flex()
        .gap(px(2.))
        .p(px(3.))
        .rounded_full()
        .bg(theme.glass)
        .border_1()
        .border_color(theme.brd)
        .child(side("Agent", true))
        .child(
            side("Browser", false)
                .id("fa-to-browser")
                .named(|| "fa-to-browser".into())
                .cursor_pointer()
                .hover(move |style| style.bg(theme.raise))
                .on_click(cx.listener(|home, _, window, cx| home.request_browser_mode(window, cx))),
        )
}

/// The button that opens and closes a side panel, with a dot when the closed panel holds something that waits.
fn toggle(
    id: &'static str,
    icon: &'static str,
    open: bool,
    waits: bool,
    theme: SfTheme,
    on_click: impl Fn(&gpui::ClickEvent, &mut Window, &mut gpui::App) + 'static,
) -> impl IntoElement {
    div()
        .id(id)
        .named(move || id.into())
        .relative()
        .flex_none()
        .size(px(38.))
        .rounded(px(12.))
        .flex()
        .items_center()
        .justify_center()
        .cursor_pointer()
        .bg(if open { theme.raise } else { clear() })
        .hover(move |style| style.bg(theme.raise))
        .child(sf_icon(
            icon,
            20.,
            if open { theme.act } else { theme.ink2 },
        ))
        .when(waits, |button| {
            button.child(
                div()
                    .absolute()
                    .top(px(6.))
                    .right(px(6.))
                    .size(px(8.))
                    .rounded_full()
                    .bg(theme.acc)
                    .border_1()
                    .border_color(theme.bg),
            )
        })
        .on_click(on_click)
}

fn mood(
    id: &'static str,
    icon: &'static str,
    on: bool,
    theme: SfTheme,
    on_click: impl Fn(&gpui::ClickEvent, &mut Window, &mut gpui::App) + 'static,
) -> impl IntoElement {
    div()
        .id(id)
        .named(move || id.into())
        .size(px(32.))
        .rounded_full()
        .flex()
        .items_center()
        .justify_center()
        .cursor_pointer()
        .bg(if on { theme.ink } else { clear() })
        .when(!on, |button| {
            button.hover(move |style| style.bg(theme.raise))
        })
        .child(sf_icon(icon, 17., if on { theme.bg } else { theme.ink2 }))
        .on_click(on_click)
}
