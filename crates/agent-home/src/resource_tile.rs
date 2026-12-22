//! The tile that says what sort of resource a run used: a note for something remembered, else the first letter of its
//! name in a colour of the name's own. The wires over Full Agent's page and the card of a run in the panel show it.

use design_tokens::{Hue, Tokens};
use gpui::{Div, FontWeight, SharedString, div, prelude::*, px};

use crate::assets::sf_icon_w;

/// The tile of the resource called `title`, `size` across.
pub(crate) fn resource_tile(memory: bool, title: &str, size: f32, dark: bool) -> Div {
    let tile = div()
        .flex_none()
        .size(px(size))
        .flex()
        .items_center()
        .justify_center();
    if memory {
        let t = Tokens::of(dark);
        return tile.rounded_full().bg(t.memory_wash).child(sf_icon_w(
            "doc",
            size * 0.6,
            "2",
            t.memory,
        ));
    }
    let hues = [
        Hue::Blue,
        Hue::Green,
        Hue::Pink,
        Hue::Purple,
        Hue::Cyan,
        Hue::Yellow,
        Hue::Red,
    ];
    let hash = title.bytes().fold(0usize, |hash, byte| {
        hash.wrapping_mul(31) + usize::from(byte)
    });
    let tone = hues[hash % hues.len()].tone(dark);
    let letter = title.chars().next();
    let letter = letter.map(|letter| letter.to_uppercase().to_string());
    tile.rounded(px(size * 0.3))
        .bg(tone.tray)
        .text_color(tone.ink)
        .text_size(px(size * 0.5))
        .line_height(px(size * 0.5))
        .font_weight(FontWeight::BOLD)
        .child(SharedString::from(letter.unwrap_or_default()))
}
