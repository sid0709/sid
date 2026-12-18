//! The keys of a shortcut as keycaps, one a key: small in a row, large where the keys are recorded.

use design_tokens::{control, keycap, radius, text};
use gpui::{App, SharedString, Window, div, prelude::*};

use crate::Ui;

#[derive(IntoElement)]
pub struct Keycaps {
    ui: Ui,
    keys: Vec<SharedString>,
    large: bool,
    faint: bool,
}

impl Keycaps {
    /// `keys` as a person reads them, one by one, such as ⌘ ⇧ T.
    pub fn new(ui: Ui, keys: impl IntoIterator<Item = impl Into<SharedString>>) -> Self {
        Self {
            ui,
            keys: keys.into_iter().map(Into::into).collect(),
            large: false,
            faint: false,
        }
    }

    pub fn large(mut self) -> Self {
        self.large = true;
        self
    }

    /// Drawn faint, as the keys shown while new ones are awaited.
    pub fn faint(mut self, faint: bool) -> Self {
        self.faint = faint;
        self
    }
}

impl RenderOnce for Keycaps {
    fn render(self, _: &mut Window, _: &mut App) -> impl IntoElement {
        let tk = self.ui.tk;
        let (size, pad, gap, text_size, corner) = if self.large {
            (
                keycap::LARGE,
                keycap::LARGE_PAD_X,
                keycap::LARGE_GAP,
                keycap::LARGE_TEXT,
                radius::ROW,
            )
        } else {
            (
                keycap::SMALL,
                keycap::SMALL_PAD_X,
                keycap::SMALL_GAP,
                keycap::SMALL_TEXT,
                keycap::SMALL_RADIUS,
            )
        };
        div()
            .flex()
            .items_center()
            .gap(gap)
            .when(self.faint, |caps| caps.opacity(control::DISABLED_OPACITY))
            .children(self.keys.into_iter().map(|key| {
                div()
                    .min_w(size)
                    .h(size)
                    .px(pad)
                    .flex()
                    .items_center()
                    .justify_center()
                    .rounded(corner)
                    .bg(tk.card)
                    .border_1()
                    .border_color(tk.hairline_control)
                    .text_size(text_size)
                    .font_weight(text::SEMIBOLD)
                    .child(key)
            }))
    }
}
