//! The line under the field. The canvas has one sentence there; ours says what the way of taking part that the person
//! chose does, and a press on it opens the choice. At its right are four small buttons, for files to go with the words, how
//! Sid sees the page, the model and the microphone.

use agent_home::{Participation, files::Says};
use design_tokens::{Tokens, radius};
use gpui::{ClickEvent, Context, Div, Pixels, Stateful, Window, div, prelude::*, px};

use super::{ASKS, Anchors, CHECKS, DECIDES, HELD, Press, READS, chevron, tip};
use crate::{
    chrome::{KeepsPress, popup::Popup},
    icons::icon,
    lively::Palette,
    locale::t,
    sidebar::files,
};

/// How far the buttons stand out over the line of the words, and under it.
pub(super) const OVER: Pixels = px(4.);
const HEIGHT: Pixels = px(24.);

/// What the line is drawn from.
pub(super) struct Line<'a> {
    pub(super) part: Participation,
    /// A run is on: what is picked drives the next one, so it is held.
    pub(super) held: bool,
    pub(super) open: Option<Popup>,
    /// Where the buttons that open menus say they are drawn.
    pub(super) anchors: &'a Anchors,
    /// What is wrong with how the page is shown to the model.
    pub(super) warning: Option<&'static str>,
    /// The model that drives, and what is to know of it.
    pub(super) model: String,
    /// Whether the microphone listens; none where there is no dictation.
    pub(super) listens: Option<bool>,
}

/// What a way of taking part does, in the words the line has room for and in full.
pub(super) fn says(part: Participation) -> (&'static str, &'static str) {
    match part {
        Participation::AskFirst => ("Asks before it agrees, submits or signs up", ASKS),
        Participation::Auto => ("Decides by itself, within what you write", DECIDES),
        Participation::ReadOnly => ("Reads and searches. Never clicks or types", READS),
        Participation::Steps => ("Checks with you before each important step", CHECKS),
    }
}

impl Line<'_> {
    pub(super) fn draw<V: 'static>(
        self,
        palette: Palette,
        cx: &Context<V>,
        act: impl Fn(&mut V, Press, &mut Window, &mut Context<V>) + Clone + 'static,
    ) -> Div {
        let tokens = Tokens::of(palette.dark);
        let pressed = |press: Press| {
            let act = act.clone();
            cx.listener(move |view, _: &ClickEvent, window, cx| act(view, press, window, cx))
        };
        let (words, help) = says(self.part);
        let part = div()
            .id("sid-autonomy")
            .relative()
            .h(HEIGHT)
            .min_w_0()
            .flex()
            .items_center()
            .gap(px(3.))
            .pl(px(6.))
            .pr(px(4.))
            .rounded(radius::button(24.))
            .keeps_press()
            .debug_selector(|| "line part".into())
            .child(self.anchors.mark(Popup::SidAutonomy))
            .child(
                div()
                    .min_w_0()
                    .truncate()
                    .debug_selector(|| "line words".into())
                    .child(t(words)),
            )
            .tooltip(tip(t(help), palette))
            .when(!self.held, |part| {
                part.cursor_pointer()
                    .hover(move |style| style.bg(tokens.hover_ghost))
                    .when(self.open == Some(Popup::SidAutonomy), |part| {
                        part.bg(tokens.fill_hover)
                    })
                    .child(chevron(palette))
                    .on_click(pressed(Press::Menu(Popup::SidAutonomy)))
            });
        let attach = small("sid-attach", "agent-home/icon/clip", palette, false)
            .debug_selector(|| "line attach".into())
            .hover(move |style| style.bg(tokens.hover_ghost))
            .tooltip(tip(files::says(Says::Attach), palette))
            .on_click(pressed(Press::Attach));
        let sees = small("sid-options", "sliders", palette, self.warning.is_some())
            .debug_selector(|| "line sees".into())
            .child(self.anchors.mark(Popup::SidOptions))
            .when(self.open == Some(Popup::SidOptions), |button| {
                button.bg(tokens.fill_hover)
            })
            .hover(move |style| style.bg(tokens.hover_ghost))
            .tooltip(tip(
                self.warning.unwrap_or(t("How I see the page")),
                palette,
            ))
            .on_click(pressed(Press::Menu(Popup::SidOptions)));
        let model = small("sid-model", "cpu", palette, false)
            .debug_selector(|| "line model".into())
            .child(self.anchors.mark(Popup::SidModel))
            .tooltip(tip(self.model, palette))
            .map(|button| {
                if self.held {
                    return button.cursor_default().opacity(HELD);
                }
                button
                    .when(self.open == Some(Popup::SidModel), |button| {
                        button.bg(tokens.fill_hover)
                    })
                    .hover(move |style| style.bg(tokens.hover_ghost))
                    .on_click(pressed(Press::Menu(Popup::SidModel)))
            });
        let voice = self.listens.map(|listens| {
            small("sid-composer-voice", "mic", palette, listens)
                .debug_selector(|| "line voice".into())
                .when(listens, |button| button.bg(tokens.fill_hover))
                .hover(move |style| style.bg(tokens.hover_ghost))
                .tooltip(tip(
                    if listens {
                        t("Stop voice input")
                    } else {
                        t("Start voice input")
                    },
                    palette,
                ))
                .on_click(pressed(Press::Voice))
        });
        div()
            .h(HEIGHT)
            .px(px(4.))
            .flex()
            .items_center()
            .gap(px(2.))
            .text_size(px(12.))
            .line_height(px(16.))
            .text_color(tokens.ink_secondary)
            .child(div().flex_1().min_w_0().flex().child(part))
            .child(attach)
            .child(sees)
            .child(model)
            .children(voice)
    }
}

/// One of the small buttons, its mark in amber when something is up with it.
fn small(id: &'static str, glyph: &'static str, palette: Palette, amber: bool) -> Stateful<Div> {
    let color = if amber { palette.amber } else { palette.icon };
    div()
        .id(id)
        .relative()
        .size(HEIGHT)
        .flex_none()
        .flex()
        .items_center()
        .justify_center()
        .rounded(radius::button(24.))
        .cursor_pointer()
        .keeps_press()
        .child(icon(glyph, 14., color))
}
