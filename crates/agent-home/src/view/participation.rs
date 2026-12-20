//! How much the person takes part in what Sid does, chosen under the composer as the panel's pill chooses it: Read
//! only, Step by step, Ask first or Auto. The choice is the app's setting, shared with the panel; the harness runs a
//! mission the way it was set when the mission began, so the choice waits while the mission shown works.

use design_tokens::radius;
use gpui::{Context, Corner, Div, FontWeight, Stateful, anchored, deferred, div, prelude::*, px};

use super::parts::hint;
use crate::{
    AgentHome, LiveRequest,
    assets::{sf_icon, sf_icon_w},
    named::Named as _,
    theme::SfTheme,
};

/// How much the person takes part in a mission, from the most to the least.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Participation {
    /// Sid reads, scrolls, opens and searches pages, and never clicks, types or sends.
    ReadOnly,
    /// Sid checks in before each important step, and asks each time before what commits beyond the page.
    Steps,
    /// Sid asks before what commits beyond the page, and remembers a yes for that site.
    #[default]
    AskFirst,
    /// Sid makes every decision; what the person writes is the only limit.
    Auto,
}

impl Participation {
    pub const ALL: [Self; 4] = [Self::ReadOnly, Self::Steps, Self::AskFirst, Self::Auto];

    /// Its name, as the panel's pill says it.
    pub fn name(self) -> &'static str {
        match self {
            Self::ReadOnly => "Read only",
            Self::Steps => "Step by step",
            Self::AskFirst => "Ask first",
            Self::Auto => "Auto",
        }
    }

    /// What it means, as the panel's menu says it.
    fn about(self) -> &'static str {
        match self {
            Self::ReadOnly => {
                "I read, scroll, open and search pages for you, but never click, type or send anything."
            }
            Self::Steps => {
                "I check with you before each important step, and every time before I agree, submit or sign up for you."
            }
            Self::AskFirst => {
                "I check with you before I agree, certify, submit or sign up for you, and remember a yes for that site."
            }
            Self::Auto => "I make every decision. What you write is the only limit.",
        }
    }

    /// The word the element of its row is named by.
    fn key(self) -> &'static str {
        match self {
            Self::ReadOnly => "read-only",
            Self::Steps => "steps",
            Self::AskFirst => "ask-first",
            Self::Auto => "auto",
        }
    }
}

impl AgentHome {
    /// The choice as the app has it now.
    pub fn set_participation(&mut self, participation: Participation, cx: &mut Context<Self>) {
        if self.participation != participation {
            self.participation = participation;
            cx.notify();
        }
    }

    fn toggle_participation(&mut self, cx: &mut Context<Self>) {
        self.participation_open = !self.participation_open;
        cx.notify();
    }

    fn close_participation(&mut self, cx: &mut Context<Self>) {
        if self.participation_open {
            self.participation_open = false;
            cx.notify();
        }
    }

    /// The person chose: the window keeps it as the app's setting and hands it back.
    fn choose_participation(&mut self, participation: Participation, cx: &mut Context<Self>) {
        self.participation_open = false;
        self.participation = participation;
        cx.emit(LiveRequest::Participation(participation));
        cx.notify();
    }
}

/// The pill under the composer, with its menu over it while open. It waits, dim, while the mission shown works.
pub(super) fn chip(home: &AgentHome, theme: SfTheme, cx: &Context<AgentHome>) -> Div {
    let t = theme.t;
    let held = home.shown().is_some_and(|mission| mission.card.can_stop);
    let current = home.participation;
    let pill = div()
        .id("fa-participation")
        .named(|| "fa-participation".into())
        .flex_none()
        .h(px(24.))
        .pl(px(9.))
        .pr(px(6.))
        .flex()
        .items_center()
        .gap(px(3.))
        .rounded(radius::button(24.))
        .border_1()
        .border_color(t.hairline_control)
        .text_size(px(12.))
        .line_height(px(16.))
        .font_weight(FontWeight::MEDIUM)
        .text_color(t.ink)
        .child(current.name())
        .child(sf_icon_w("chev", 12., "2", t.ink_secondary))
        .map(|pill| {
            if held {
                pill.opacity(0.5)
                    .tooltip(hint("A mission at work keeps the way it began", theme))
            } else {
                pill.cursor_pointer()
                    .hover(move |style| style.bg(t.hover_ghost))
                    .tooltip(hint("How much Sid checks with you", theme))
                    .on_click(cx.listener(|home, _, _, cx| home.toggle_participation(cx)))
            }
        });
    div()
        .relative()
        .flex_none()
        .child(pill)
        .when(home.participation_open && !held, |place| {
            // Over the pill: the composer is at the foot of the window.
            place.child(
                div().absolute().top_0().left_0().child(
                    deferred(
                        anchored()
                            .anchor(Corner::BottomLeft)
                            .snap_to_window_with_margin(px(8.))
                            .child(menu(current, theme, cx)),
                    )
                    .with_priority(1),
                ),
            )
        })
}

fn menu(current: Participation, theme: SfTheme, cx: &Context<AgentHome>) -> Stateful<Div> {
    let t = theme.t;
    div()
        .id("fa-participation-menu")
        .named(|| "fa-participation-menu".into())
        .occlude()
        .mb(px(6.))
        .w(px(320.))
        .p(px(4.))
        .flex()
        .flex_col()
        .gap(px(2.))
        .rounded(px(14.))
        .bg(t.card)
        .border_1()
        .border_color(t.hairline_control)
        .shadow(design_tokens::shadow(t.shadow_pop))
        .on_mouse_down_out(cx.listener(|home, _, _, cx| home.close_participation(cx)))
        .child(
            div()
                .px(px(8.))
                .pt(px(6.))
                .pb(px(2.))
                .text_size(px(12.))
                .line_height(px(16.))
                .font_weight(FontWeight::SEMIBOLD)
                .text_color(t.ink_secondary)
                .child("When I ask you first"),
        )
        .children(
            Participation::ALL
                .into_iter()
                .map(|choice| row(choice, choice == current, theme, cx)),
        )
}

fn row(
    choice: Participation,
    picked: bool,
    theme: SfTheme,
    cx: &Context<AgentHome>,
) -> Stateful<Div> {
    let t = theme.t;
    div()
        .id(("fa-participation-row", choice as usize))
        .named(move || format!("fa-participation-{}", choice.key()))
        .px(px(8.))
        .py(px(7.))
        .flex()
        .items_start()
        .gap(px(8.))
        .rounded(px(10.))
        .cursor_pointer()
        .when(picked, |row| row.bg(t.fill_chip))
        .hover(move |style| style.bg(t.hover_ghost))
        .child(
            div()
                .flex_1()
                .min_w_0()
                .flex()
                .flex_col()
                .gap(px(1.))
                .child(
                    div()
                        .text_size(px(13.))
                        .line_height(px(16.))
                        .font_weight(FontWeight::SEMIBOLD)
                        .text_color(t.ink)
                        .child(choice.name()),
                )
                .child(
                    div()
                        .text_size(px(12.))
                        .line_height(px(16.))
                        .text_color(t.ink_secondary)
                        .child(choice.about()),
                ),
        )
        .when(picked, |row| row.child(sf_icon("check", 14., t.ink)))
        .on_click(cx.listener(move |home, _, _, cx| home.choose_participation(choice, cx)))
}
