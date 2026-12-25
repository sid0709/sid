//! A sheet over a page, on a scrim that takes every press under it: its title, what it says, what
//! is in it, and its buttons at its end. It arrives as the canvas's things do: the scrim fades in
//! while the card rises into place, for `motion::SLOW` on the canvas's curve.

use design_tokens::{motion, radius, shadow, sheet, text};
use gpui::{
    Animation, AnimationExt, AnyElement, App, ElementId, SharedString, Window, div, prelude::*, px,
    relative,
};

use crate::{
    Ui,
    motion::{faded, reduced_motion},
};

/// How far below its place the card starts to rise.
const RISE: f32 = 12.;

#[derive(IntoElement)]
pub struct Sheet {
    ui: Ui,
    id: ElementId,
    title: SharedString,
    line: Option<SharedString>,
    body: Vec<AnyElement>,
    actions: Vec<AnyElement>,
}

impl Sheet {
    pub fn new(ui: Ui, id: impl Into<ElementId>, title: impl Into<SharedString>) -> Self {
        Self {
            ui,
            id: id.into(),
            title: title.into(),
            line: None,
            body: Vec::new(),
            actions: Vec::new(),
        }
    }

    pub fn line(mut self, line: Option<SharedString>) -> Self {
        self.line = line;
        self
    }

    pub fn body(mut self, body: impl IntoIterator<Item = AnyElement>) -> Self {
        self.body.extend(body);
        self
    }

    pub fn actions(mut self, actions: impl IntoIterator<Item = AnyElement>) -> Self {
        self.actions.extend(actions);
        self
    }
}

impl RenderOnce for Sheet {
    fn render(self, _: &mut Window, _: &mut App) -> impl IntoElement {
        let tk = self.ui.tk;
        let card = div()
            .relative()
            .w(sheet::WIDTH)
            .max_w(relative(1.))
            .p(sheet::PAD)
            .flex()
            .flex_col()
            .gap(sheet::GAP)
            .rounded(radius::SHEET)
            .bg(tk.card)
            .shadow(
                shadow(tk.card_edge)
                    .into_iter()
                    .take(1)
                    .chain(shadow(tk.shadow_sheet))
                    .collect(),
            )
            .child(
                div()
                    .flex()
                    .flex_col()
                    .text_size(text::HEADING.size)
                    .line_height(text::HEADING.line_height)
                    .font_weight(text::SEMIBOLD)
                    .child(self.title),
            )
            .when_some(self.line, |card, line| {
                card.child(
                    div()
                        .flex()
                        .flex_col()
                        .text_size(text::DETAIL.size)
                        .line_height(text::DETAIL.line_height)
                        .text_color(tk.ink_secondary)
                        .child(line),
                )
            })
            .children(self.body)
            .child(
                div()
                    .pt(sheet::ACTIONS_TOP)
                    .flex()
                    .justify_end()
                    .gap(sheet::ACTIONS_GAP)
                    .children(self.actions),
            );
        let scrim = div()
            .id(self.id.clone())
            .absolute()
            .inset_0()
            .occlude()
            .p(sheet::MARGIN)
            .flex()
            .items_center()
            .justify_center()
            .rounded(design_tokens::pane::RADIUS)
            .bg(tk.scrim);
        if reduced_motion() {
            return scrim.child(card).into_any_element();
        }
        let arriving = Animation::new(motion::SLOW).with_easing(motion::ease);
        scrim
            .child(card.with_animation(
                ElementId::Name(SharedString::from("sheet-rise")),
                arriving.clone(),
                |card, t| card.top(px(RISE * (1. - t))).opacity(t),
            ))
            .with_animation(
                ElementId::Name(SharedString::from("sheet-scrim")),
                arriving,
                move |scrim, t| scrim.bg(faded(tk.scrim, t)),
            )
            .into_any_element()
    }
}
