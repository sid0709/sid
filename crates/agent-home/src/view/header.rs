//! The rows at the top (docs/full-agent-harness.md §12.4): over the page, the mission shown, how it stands and what
//! the person may do with it; at the left, the button back to the tabs; over the agent's panel, the person. What is
//! offered is what the harness says may be done now. The places between them that nothing sits on move the window as
//! a title bar does (`AgentHome::moves_window`).

use crate::named::Named as _;
use design_tokens::radius;
use gpui::{
    Context, Div, FontWeight, IntoElement, MouseButton, MouseDownEvent, SharedString,
    Transformation, Window, WindowControlArea, div, prelude::*, px, radians,
};
use sid_harness::mission::{Intent, board::Standing};

use super::{
    dock::{dot_of, status},
    parts::{chip, round, sid},
};
use crate::{AgentHome, assets::sf_icon, home::Shown, profile, theme::SfTheme};

/// The room the window's own buttons take at the left on a Mac.
pub(super) fn inset(window: &Window) -> f32 {
    if cfg!(target_os = "macos") && !window.is_fullscreen() {
        66.0
    } else {
        0.0
    }
}

/// A place that moves the window as a title bar does. On Windows the system moves the window by these; on a Mac the
/// window does, when told of the press.
pub(super) fn drag(name: &'static str, cx: &Context<AgentHome>) -> Div {
    div()
        .named(move || name.into())
        .flex_1()
        .h_full()
        .window_control_area(WindowControlArea::Drag)
        .on_mouse_down(
            MouseButton::Left,
            cx.listener(|home, event: &MouseDownEvent, window, cx| {
                home.press_window(event, window, cx)
            }),
        )
}

/// The button back to the tabs.
pub(super) fn tabs(theme: SfTheme, cx: &Context<AgentHome>) -> impl IntoElement {
    let t = theme.t;
    div()
        .id("fa-to-browser")
        .named(|| "fa-to-browser".into())
        .flex_none()
        .h(px(30.))
        .pl(px(8.))
        .pr(px(12.))
        .flex()
        .items_center()
        .gap(px(6.))
        .rounded(radius::button(30.))
        .bg(design_tokens::Fills::of(theme.dark).wash)
        .text_size(px(13.))
        .line_height(px(16.))
        .font_weight(FontWeight::SEMIBOLD)
        .text_color(t.ink)
        .cursor_pointer()
        .hover(move |style| style.bg(t.card))
        .child(
            sf_icon("chev", 14., t.ink_icon)
                .with_transformation(Transformation::rotate(radians(std::f32::consts::FRAC_PI_2))),
        )
        .child("Tabs")
        .on_click(cx.listener(|home, _, window, cx| home.request_browser_mode(window, cx)))
}

/// The row over the page. `corner`: the button back to the tabs stands at its left, for the window has no rail.
pub(super) fn render(
    home: &AgentHome,
    corner: bool,
    theme: SfTheme,
    window: &Window,
    cx: &Context<AgentHome>,
) -> Div {
    let shown = home.shown();
    let (title, sub) = match shown {
        Some(mission) => (
            mission.snapshot.title.clone(),
            format!(
                "{} · {}",
                if mission.card.talk {
                    "Conversation"
                } else {
                    "Mission"
                },
                sub_of(mission)
            ),
        ),
        None => (
            "Your desk".to_owned(),
            "Nothing is running. Hand me a task, or ask me something.".to_owned(),
        ),
    };
    div()
        .named(|| "fa-header".into())
        .relative()
        .flex_none()
        .w_full()
        .h(design_tokens::full::HEADER_HEIGHT)
        .px(px(8.))
        .flex()
        .items_center()
        .gap(px(10.))
        .when(corner, |row| {
            row.child(div().flex_none().w(px(inset(window))).h_full().child(""))
                .child(tabs(theme, cx))
        })
        .child(sid(30., 0.))
        .child(
            div()
                .flex_1()
                .min_w_0()
                .h_full()
                .flex()
                .flex_col()
                .justify_center()
                .named(|| "fa-drag-name".into())
                .window_control_area(WindowControlArea::Drag)
                .on_mouse_down(
                    MouseButton::Left,
                    cx.listener(|home, event: &MouseDownEvent, window, cx| {
                        home.press_window(event, window, cx)
                    }),
                )
                .child(
                    div()
                        .truncate()
                        .text_size(px(16.))
                        .line_height(px(22.))
                        .font_weight(FontWeight::SEMIBOLD)
                        .child(SharedString::from(title)),
                )
                .child(
                    div()
                        .truncate()
                        .text_size(px(12.))
                        .line_height(px(16.))
                        .text_color(theme.ink2)
                        .child(SharedString::from(sub)),
                ),
        )
        .children(shown.map(|mission| standing_pill(mission, theme)))
        .children(shown.map(|mission| actions(mission, theme, cx)))
}

/// What the agent is at, for the line under the mission's name.
fn sub_of(mission: &Shown) -> String {
    let card = &mission.card;
    match card.standing {
        Standing::Taken => "Sid waits until you give the tab back".to_owned(),
        Standing::NeedsYou => "Waiting for you in the conversation".to_owned(),
        _ if card.step.is_empty() => status(mission),
        _ => card.step.clone(),
    }
}

/// How the mission stands: a dot and the words, in the colour of the state.
fn standing_pill(mission: &Shown, theme: SfTheme) -> Div {
    let t = theme.t;
    let standing = mission.card.standing;
    let (bg, ink) = match standing {
        Standing::Working => (t.link_wash, t.link),
        Standing::NeedsYou | Standing::Taken => (t.waiting_wash, t.waiting),
        Standing::Done => (t.success_wash, t.success),
        Standing::Idle | Standing::Failed | Standing::Stopped => (t.fill_chip, t.ink_secondary),
    };
    div()
        .flex_none()
        .h(px(24.))
        .px(px(10.))
        .flex()
        .items_center()
        .gap(px(6.))
        .rounded_full()
        .bg(bg)
        .text_size(px(12.))
        .line_height(px(16.))
        .font_weight(FontWeight::SEMIBOLD)
        .text_color(ink)
        .whitespace_nowrap()
        .child(
            div()
                .size(px(8.))
                .rounded_full()
                .bg(dot_of(standing, theme)),
        )
        .child(SharedString::from(status(mission)))
}

/// The person's part in the mission: take its tab over while the run works, give it back, continue after acting on
/// the page, go to the tab, stop the run, or run it again once it ended.
fn actions(mission: &Shown, theme: SfTheme, cx: &Context<AgentHome>) -> Div {
    let key = mission.key;
    let card = &mission.card;
    let taken = card.standing == Standing::Taken;
    let live = card.standing.is_live();
    let again = match card.standing {
        Standing::Failed | Standing::Stopped => "Try again",
        _ => "Run again",
    };
    div()
        .flex_none()
        .flex()
        .items_center()
        .gap(px(6.))
        .when(card.can_take_over, |row| {
            row.child(chip(
                format!("fa-take-{key}"),
                "Take over",
                theme,
                cx.listener(move |home, _, _, cx| home.intend(key, Intent::TakeOver, cx)),
            ))
        })
        .when(taken, |row| {
            row.child(chip(
                format!("fa-give-{key}"),
                "Give back to Sid",
                theme,
                cx.listener(move |home, _, _, cx| home.intend(key, Intent::GiveBack, cx)),
            ))
        })
        .when(card.can_continue, |row| {
            row.child(chip(
                format!("fa-go-on-{key}"),
                "Continue",
                theme,
                cx.listener(move |home, _, _, cx| home.intend(key, Intent::Continue, cx)),
            ))
        })
        .when(live, |row| {
            row.child(chip(
                format!("fa-tab-{key}"),
                "Open tab",
                theme,
                cx.listener(move |home, _, _, cx| home.open_tab(key, cx)),
            ))
        })
        .when(!live && !card.talk, |row| {
            row.child(chip(
                format!("fa-ended-tab-{key}"),
                "Open tab",
                theme,
                cx.listener(move |home, _, _, cx| home.open_tab(key, cx)),
            ))
        })
        .when(!live && mission.request().is_some(), |row| {
            row.child(chip(
                format!("fa-again-{key}"),
                again,
                theme,
                cx.listener(move |home, _, _, cx| home.run_again(key, cx)),
            ))
        })
        .when(card.can_stop, |row| {
            row.child(round(
                format!("fa-stop-{key}"),
                "x",
                "Stop",
                theme,
                cx.listener(move |home, _, _, cx| home.intend(key, Intent::Stop, cx)),
            ))
        })
}

/// The row over the agent's panel: the person, with the name when there is room.
pub(super) fn person(
    home: &AgentHome,
    width: f32,
    theme: SfTheme,
    window: &Window,
    cx: &Context<AgentHome>,
) -> Div {
    let _ = window;
    div()
        .named(|| "fa-person".into())
        .flex_none()
        .w(design_tokens::full::PANEL_WIDTH)
        .h(design_tokens::full::HEADER_HEIGHT)
        .flex()
        .items_center()
        .gap(px(4.))
        .child(drag("fa-drag-right", cx))
        .when_some(home.profile(cx), |row, badge| {
            row.child(profile::render(&badge, width >= 1100., theme, cx))
        })
}
