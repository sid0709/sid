//! The small card of a file the person hands over: its mark, its name, and what it is and how large. The box shows those
//! that go with the next message, and the chat those that went with one.

use design_tokens::{Tokens, file::small, radius, run};
use gpui::{Div, FontWeight, SharedString, Stateful, div, prelude::*, px};
use sid_harness::mission::MadeFile;

use super::{Say, card::kind, look::Sight, mark::mark, name::name};
use crate::named::Named as _;

/// The card, for the view to put what a press does on it. `key` tells its elements apart from every other's. It is as wide
/// as the others beside it, and never wider than what it stands in.
pub fn small_card(key: String, file: &MadeFile, dark: bool, say: Say) -> Stateful<Div> {
    shown(key, file, Sight::of_file(file), dark, say)
}

/// The card of a file with this look, when it has one.
pub(super) fn shown(
    key: String,
    file: &MadeFile,
    sight: Option<Sight>,
    dark: bool,
    say: Say,
) -> Stateful<Div> {
    let t = Tokens::of(dark);
    let named = key.clone();
    let words = key.clone();
    div()
        .id(SharedString::from(key))
        .named(move || named)
        .flex_none()
        .w(small::WIDTH)
        .max_w_full()
        .h(small::HEIGHT)
        .px(small::PAD)
        .flex()
        .items_center()
        .gap(small::GAP)
        .rounded(radius::FIELD)
        .bg(t.card)
        .border_1()
        .border_color(run::Colors::of(dark).chip_line)
        .child(mark(
            &file.media,
            sight,
            (small::TILE, small::TILE_RADIUS, small::MARK),
            dark,
        ))
        .child(
            div()
                .named(move || format!("{words}-words"))
                .flex_1()
                .min_w_0()
                .flex()
                .flex_col()
                .child(
                    name(&file.name)
                        .text_size(px(13.))
                        .line_height(px(17.))
                        .font_weight(FontWeight::MEDIUM)
                        .text_color(t.ink),
                )
                .child(
                    div()
                        .truncate()
                        .text_size(px(12.))
                        .line_height(px(15.))
                        .text_color(t.ink_secondary)
                        .child(kind(file, say)),
                ),
        )
}
