//! A tile with a letter on a colour of its own, as an app with no picture of its own is shown.

use design_tokens::{text, tile};
use gpui::{App, SharedString, Window, div, hsla, prelude::*};

/// The first letter of a name, white on the colour of `hue` (degrees).
#[derive(IntoElement)]
pub struct Monogram {
    letter: SharedString,
    hue: f32,
}

impl Monogram {
    pub fn new(name: &str, hue: f32) -> Self {
        let letter = name
            .chars()
            .next()
            .map(|first| first.to_uppercase().to_string())
            .unwrap_or_default();
        Self {
            letter: letter.into(),
            hue,
        }
    }
}

impl RenderOnce for Monogram {
    fn render(self, _: &mut Window, _: &mut App) -> impl IntoElement {
        div()
            .flex()
            .flex_none()
            .items_center()
            .justify_center()
            .size(tile::SIZE)
            .rounded(tile::RADIUS)
            .bg(hsla(self.hue / 360., tile::SATURATION, tile::LIGHTNESS, 1.))
            .text_color(gpui::white())
            .text_size(text::LABEL.size)
            .line_height(text::LABEL.line_height)
            .font_weight(text::BOLD)
            .child(self.letter)
    }
}
