//! The start page of a Tor window: where Tor stands, in a bar that fills as it connects and the four
//! steps of its start in words, what being connected means, what the Tor Project's check service
//! saw, and how to see for oneself that the window goes through Tor.

use design_tokens::radius;
use gpui::{Context, Div, FontWeight, SharedString, div, prelude::*, px, relative, rgb, rgba};

use crate::{
    app::tor::{self, Check, Status, stage},
    icons::icon,
    locale::t,
    window::{
        BrowserWindow,
        tor::{ACCENT, BAD, GOOD, check_line, headline},
    },
};

/// The ground of a Tor window's start page.
pub(super) const GROUND: u32 = 0x0e0918;

/// The inks of a Tor window's start page, which stands on its own dark ground.
#[derive(Clone, Copy)]
pub(super) struct Palette {
    ink: u32,
    muted: u32,
    line: u32,
    glass: u32,
}

impl Palette {
    pub(super) fn new(dark: bool) -> Self {
        if dark {
            Self {
                ink: 0xeaf0ff,
                muted: 0xb3bdd3,
                line: 0xffffff21,
                glass: 0xffffff0e,
            }
        } else {
            Self {
                ink: 0x18203a,
                muted: 0x4a566f,
                line: 0x18203a24,
                glass: 0xffffffb8,
            }
        }
    }
}

pub(super) fn render(palette: Palette, cx: &Context<BrowserWindow>) -> Div {
    let view = tor::published();
    let (status, filled) = headline(&view.status);
    let current = match &view.status {
        Status::Connecting { percent, .. } => Some(stage::step(*percent)),
        Status::Off | Status::Starting => Some(0),
        Status::Ready | Status::Failed(_) => None,
    };
    let ready = matches!(view.status, Status::Ready);
    let fill = match &view.status {
        Status::Failed(_) => BAD,
        Status::Ready if matches!(view.check, Check::Through(_)) => GOOD,
        _ => ACCENT,
    };
    let meaning = match &view.status {
        Status::Connecting { percent, .. } => stage::meaning(stage::step(*percent)).to_owned(),
        Status::Off | Status::Starting => {
            t("Nothing this window loads leaves your computer until Tor is connected.").to_owned()
        }
        Status::Ready => stage::connected_meaning().to_owned(),
        Status::Failed(why) => why.clone(),
    };
    let steps = stage::STEPS.iter().enumerate().map(|(index, name)| {
        let done = ready || current.is_some_and(|at| index < at);
        let here = current == Some(index);
        let color = if done || here { ACCENT } else { palette.muted };
        div()
            .flex_1()
            .flex()
            .items_center()
            .gap(px(6.))
            .text_size(px(12.5))
            .text_color(rgb(if here { palette.ink } else { color }))
            .when(here, |step| step.font_weight(FontWeight::SEMIBOLD))
            .child(
                div()
                    .size(px(18.))
                    .flex_none()
                    .rounded_full()
                    .flex()
                    .items_center()
                    .justify_center()
                    .text_size(px(11.))
                    .border_1()
                    .border_color(rgb(color))
                    .when(done, |dot| dot.bg(rgb(ACCENT)).text_color(rgb(GROUND)))
                    .child(SharedString::from(if done {
                        "✓".to_owned()
                    } else {
                        (index + 1).to_string()
                    })),
            )
            .child(div().min_w_0().truncate().child(t(name)))
    });
    let checked = check_line(&view.check);
    let button = |id: &'static str, label: &'static str, strong: bool| {
        div()
            .id(id)
            .h(px(34.))
            .px(px(14.))
            .flex()
            .items_center()
            .rounded(radius::button(34.))
            .cursor_pointer()
            .text_size(px(13.))
            .border_1()
            .border_color(rgba((ACCENT << 8) | 0x99))
            .when(strong, |button| {
                button.bg(rgb(ACCENT)).text_color(rgb(GROUND))
            })
            .when(!strong, |button| {
                button.hover(move |style| style.bg(rgba((ACCENT << 8) | 0x22)))
            })
            .child(t(label))
    };
    div()
        .w_full()
        .max_w(px(640.))
        .mb(px(28.))
        .flex()
        .flex_col()
        .gap(px(14.))
        .child(
            div()
                .flex()
                .items_center()
                .gap(px(12.))
                .child(icon("shield", 34., ACCENT))
                .child(
                    div()
                        .flex()
                        .flex_col()
                        .child(
                            div()
                                .text_size(px(28.))
                                .font_weight(FontWeight::BOLD)
                                .child(t("Tor window")),
                        )
                        .child(
                            div()
                                .text_size(px(13.))
                                .text_color(rgb(palette.muted))
                                .child(t("Pages in this window go out through the Tor network.")),
                        ),
                ),
        )
        .child(
            div()
                .p(px(18.))
                .rounded(px(16.))
                .border_1()
                .border_color(rgba((ACCENT << 8) | 0x55))
                .bg(rgba(palette.glass))
                .flex()
                .flex_col()
                .gap(px(12.))
                .child(
                    div()
                        .text_size(px(17.))
                        .font_weight(FontWeight::SEMIBOLD)
                        .child(status),
                )
                .child(
                    div()
                        .h(px(8.))
                        .w_full()
                        .rounded_full()
                        .bg(rgba(palette.line))
                        .child(
                            div()
                                .h_full()
                                .w(relative(filled))
                                .rounded_full()
                                .bg(rgb(fill)),
                        ),
                )
                .child(div().flex().gap(px(8.)).children(steps))
                .child(
                    div()
                        .text_size(px(13.))
                        .line_height(px(19.))
                        .text_color(rgb(palette.muted))
                        .child(meaning),
                )
                .children(checked.map(|(said, color)| {
                    div()
                        .text_size(px(13.))
                        .line_height(px(19.))
                        .text_color(rgb(color))
                        .child(said)
                }))
                .child(
                    div()
                        .flex()
                        .flex_wrap()
                        .gap(px(8.))
                        .when(ready, |row| {
                            row.child(button("tor-start-test", "Test in a page", true).on_click(
                                cx.listener(|browser, _, window, cx| {
                                    browser.open_tor_check(window, cx);
                                }),
                            ))
                            .child(button("tor-start-check", "Check again", false).on_click(
                                cx.listener(|_, _, _, cx| tor::act(tor::Action::Check, cx)),
                            ))
                        })
                        .when(matches!(view.status, Status::Failed(_)), |row| {
                            row.child(button("tor-start-retry", "Try again", true).on_click(
                                cx.listener(|_, _, _, cx| tor::act(tor::Action::Retry, cx)),
                            ))
                        })
                        .child(button("tor-start-details", "How Tor works here", false).on_click(
                            cx.listener(|browser, _, window, cx| {
                                browser.open_builtin("sid://settings/tor", window, cx);
                            }),
                        )),
                ),
        )
        .child(
            div()
                .text_size(px(12.))
                .text_color(rgb(palette.muted))
                .child(t("This is not Tor Browser: it does not hide that it is Sid or what your browser reveals about itself.")),
        )
}
