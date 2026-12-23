//! The card of a file a run made: its mark, its name with what it is and how large under it, and what the run says it
//! is. A press on it opens the file; the buttons at its end show where the file is and keep a copy of it.

use std::rc::Rc;

use design_tokens::{Tokens, file, radius, run};
use gpui::{ClickEvent, Context, Div, FontWeight, SharedString, Stateful, Window, div, prelude::*, px};
use sid_harness::mission::MadeFile;

use super::{Say, Says, Told, look::Sight, mark::mark, name::name, size::size};
use crate::{assets::sf_icon_w, named::Named as _, run_card::cut, theme::SfTheme, view::hint};

/// What the person does with a file.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Press {
    Open,
    /// Shows where it is on the disk.
    Reveal,
    /// Keeps a copy with the person's downloads.
    Save,
}

pub struct FileCard<'a> {
    /// Tells this card's elements apart from every other's.
    pub key: String,
    pub file: &'a MadeFile,
    /// What came of the last press, for the moment it is said.
    pub told: Option<Told>,
    pub dark: bool,
}

/// Whether the file is where the chat's files are: one that went has no place.
pub(super) fn is_there(file: &MadeFile) -> bool {
    !file.path.as_os_str().is_empty()
}

/// What the file is and how large: "PDF · 1.2 MB".
pub(super) fn kind(file: &MadeFile, say: Say) -> String {
    let kind = say(Says::Kind(&file.called));
    let mut letters = kind.chars();
    let first = letters.next().map(char::to_uppercase);
    let kind: String = first.into_iter().flatten().chain(letters).collect();
    format!("{kind} · {}", size(file.bytes))
}

/// The card. What is pressed on it goes to `press`.
pub fn file_card<V: 'static>(
    card: FileCard<'_>,
    say: Say,
    cx: &Context<V>,
    press: impl Fn(&mut V, Press, &mut Window, &mut Context<V>) + 'static,
) -> Stateful<Div> {
    let FileCard {
        key,
        file: made,
        told,
        dark,
    } = card;
    let t = Tokens::of(dark);
    let there = is_there(made);
    let told = told.or((!there).then_some(Told::Gone));
    let press = Rc::new(press);
    let button = |glyph: &'static str, what: Press, says: Says<'_>| {
        let press = press.clone();
        let name = format!("{key}-{what:?}");
        div()
            .id(SharedString::from(name.clone()))
            .named(move || name)
            .flex_none()
            .size(file::BUTTON)
            .flex()
            .items_center()
            .justify_center()
            .rounded(radius::button(f32::from(file::BUTTON)))
            .cursor_pointer()
            .hover(move |style| style.bg(t.hover_ghost))
            .child(sf_icon_w(glyph, 15., "1.8", t.ink_icon))
            .tooltip(hint(say(says), SfTheme::new(dark, t.card)))
            .on_click(cx.listener(move |view, _: &ClickEvent, window, cx| {
                // The card under the button opens the file: this press is not for it.
                cx.stop_propagation();
                press(view, what, window, cx);
            }))
    };
    let under = match told {
        Some(told) => div()
            .text_color(if told == Told::Saved { t.success } else { t.error })
            .child(say(Says::Told(told))),
        None => div()
            .truncate()
            .text_color(t.ink_secondary)
            .child(kind(made, say)),
    };
    let saved = told == Some(Told::Saved);
    let buttons = there.then(|| {
        div()
            .flex_none()
            .h(file::TILE)
            .flex()
            .items_center()
            .gap(px(2.))
            .child(button("folder", Press::Reveal, Says::Reveal))
            .child(button(
                if saved { "check" } else { "download" },
                Press::Save,
                Says::Save,
            ))
    });
    let note = (!made.note.is_empty()).then(|| {
        let line = px(17.);
        cut(div().child(made.note.clone()), &made.note, line, t.card)
            .text_size(px(12.))
            .line_height(line)
            .text_color(t.ink_secondary)
    });
    let named = key.clone();
    let words = key.clone();
    div()
        .id(SharedString::from(key.clone()))
        .named(move || named)
        .w_full()
        .min_w_0()
        .px(file::PAD_X)
        .py(file::PAD_Y)
        .flex()
        .items_start()
        .gap(file::GAP)
        .rounded(radius::FIELD)
        .bg(t.card)
        .border_1()
        .border_color(run::Colors::of(dark).chip_line)
        .child(
            mark(
                &made.media,
                Sight::of_file(made),
                (file::TILE, file::TILE_RADIUS, file::MARK),
                dark,
            )
            .when(!there, |mark| mark.opacity(0.5)),
        )
        .child(
            div()
                .named(move || format!("{words}-words"))
                .flex_1()
                .min_w_0()
                .flex()
                .flex_col()
                .child(
                    div()
                        .min_h(file::TILE)
                        .flex()
                        .flex_col()
                        .justify_center()
                        .gap(px(2.))
                        .child(
                            name(&made.name)
                                .text_size(px(14.))
                                .line_height(px(20.))
                                .font_weight(FontWeight::SEMIBOLD)
                                .text_color(if there { t.ink } else { t.ink_secondary }),
                        )
                        .child(under.text_size(px(12.)).line_height(px(16.))),
                )
                .children(note),
        )
        .children(buttons)
        .when(there, |card| {
            let press = press.clone();
            card.cursor_pointer()
                .hover(move |style| style.border_color(t.hairline_strong))
                .on_click(cx.listener(move |view, _: &ClickEvent, window, cx| {
                    press(view, Press::Open, window, cx);
                }))
        })
}
