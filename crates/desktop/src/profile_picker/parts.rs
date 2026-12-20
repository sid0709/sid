//! The parts the Sid Profiles window is built from, as the canvas draws them: a profile's mark, the
//! window's buttons in their kinds, a checkbox, a field round an input, a label, and the switch in the
//! window's blue.

use design_tokens::text;
use design_ui::{Switch, Ui};
use gpui::{
    App, Div, ElementId, FontWeight, SharedString, Stateful, div, img, prelude::*, px, rgb,
};

use super::look::Look;
use crate::{
    app,
    chrome::popup::toolbar::{PROFILE_COLORS, initials, picture_image},
    icons::icon,
};

/// The colour a profile is drawn in: the one it chose, else one by its number.
pub(super) fn colour_index(id: u64, cx: &App) -> usize {
    app::directory(cx)
        .get(id)
        .and_then(|profile| profile.color)
        .map_or(id as usize, usize::from)
        % PROFILE_COLORS.len()
}

/// How big a profile's mark is drawn: across, its initials' size, and its ring's width.
#[derive(Clone, Copy)]
pub(super) struct Size(pub(super) f32, pub(super) f32, pub(super) f32);

/// On a card, in the sheet's head, in the dialog that asks to remove, and on a chip to import into.
pub(super) const ON_CARD: Size = Size(76., 26., 2.5);
pub(super) const IN_SHEET: Size = Size(52., 18., 2.);
pub(super) const IN_DIALOG: Size = Size(48., 17., 2.);
pub(super) const ON_CHIP: Size = Size(28., 11., 1.5);

/// A profile's mark: the picture of the account it signed in with, else its initials in the deep
/// shade of its colour on the pale tint, inside a ring of the colour.
pub(super) fn mark(
    look: Look,
    Size(size, letters, rim): Size,
    id: Option<u64>,
    colour: usize,
    name: &str,
    cx: &App,
) -> Div {
    let disc = div()
        .flex_none()
        .size(px(size))
        .rounded_full()
        .flex()
        .items_center()
        .justify_center();
    let picture = id
        .and_then(|id| app::directory(cx).get(id))
        .and_then(|profile| profile.picture.as_deref())
        .and_then(picture_image);
    if let Some(picture) = picture {
        return disc
            .overflow_hidden()
            .child(img(picture).size(px(size)).rounded_full());
    }
    let color = PROFILE_COLORS[colour % PROFILE_COLORS.len()];
    let (tint, deep) = look.tint(colour, color);
    let mark = disc
        .bg(tint)
        .border(px(rim))
        .border_color(rgb(color))
        .text_color(deep)
        .text_size(px(letters))
        .line_height(px(letters))
        .font_weight(FontWeight::BOLD);
    let letters = initials(name);
    if name.trim().is_empty() {
        mark.child(icon("plus", size * 0.4, crate::chrome::plain(deep)))
    } else {
        mark.child(SharedString::from(letters))
    }
}

/// What a button of the window looks like.
#[derive(Clone, Copy, PartialEq, Eq)]
pub(super) enum Kind {
    /// The blue's words inside a rim of it: Guest mode, Check.
    Outline,
    /// The blue's words alone: Import, Choose a bookmarks file.
    Link,
    /// White on the blue: Create, Save, Import.
    Primary,
    /// The ink inside a hairline: Cancel.
    Plain,
    /// White on red: Remove from picker, in the dialog that asks.
    Danger,
    /// Red words alone: Remove from picker, in the sheet.
    DangerText,
}

/// A button `height` tall with 10 pt corners, in its kind, `enabled` or greyed, with its `glyph`
/// (17 across, in the words' colour) before the words.
pub(super) fn button(
    id: impl Into<ElementId>,
    glyph: Option<&'static str>,
    label: impl Into<SharedString>,
    kind: Kind,
    height: f32,
    enabled: bool,
    look: Look,
) -> Stateful<Div> {
    let base = div()
        .id(id)
        .h(px(height))
        .flex_none()
        .flex()
        .items_center()
        .justify_center()
        .gap(px(8.))
        .px(px(if kind == Kind::Primary { 20. } else { 14. }))
        .rounded(px(10.))
        .font_weight(FontWeight::SEMIBOLD)
        .when(enabled, |button| button.cursor_pointer());
    let (accent, wash, danger, grey) = (look.accent, look.accent_wash, look.danger, look.grey);
    let button = match kind {
        Kind::Outline => base
            .text_color(accent)
            .border(px(1.5))
            .border_color(look.accent_rim)
            .hover(move |style| style.bg(wash)),
        Kind::Link => base.text_color(accent).hover(move |style| style.bg(wash)),
        Kind::Primary => base
            .text_color(rgb(0xFFFFFF))
            .bg(if enabled {
                accent
            } else {
                rgb(if look.dark { 0x4D525A } else { 0xA4B0BC })
            })
            .when(enabled, |button| {
                button
                    .hover(move |style| style.bg(rgb(if look.dark { 0x5C9CFF } else { 0x004FB3 })))
            }),
        Kind::Plain => base
            .text_color(look.tk.ink)
            .border_1()
            .border_color(look.ring)
            .hover(move |style| style.bg(grey)),
        Kind::Danger => base.text_color(rgb(0xFFFFFF)).bg(danger),
        Kind::DangerText => base.text_color(danger).hover(move |style| style.bg(grey)),
    };
    let ink = match kind {
        Kind::Outline | Kind::Link => look.accent,
        Kind::Primary | Kind::Danger => rgb(0xFFFFFF),
        Kind::Plain => look.tk.ink,
        Kind::DangerText => look.danger,
    };
    button
        .text_size(px(if height < 36. { 13. } else { 14. }))
        .when_some(glyph, |button, glyph| {
            button
                .pl(px(12.))
                .child(icon(glyph, 17., crate::chrome::plain(ink)))
        })
        .child(label.into())
}

/// A checkbox 18 across: the blue with a white check when on, a rim when off.
pub(super) fn checkbox(on: bool, look: Look) -> Div {
    let box_ = div()
        .flex_none()
        .size(px(18.))
        .rounded(px(5.))
        .flex()
        .items_center()
        .justify_center();
    if on {
        box_.bg(look.accent).child(icon("check", 14., 0xFFFFFF))
    } else {
        box_.bg(look.card)
            .border(px(1.5))
            .border_color(look.add_rim)
    }
}

/// The words over a field or a group: 13 on 18, in the weight of a label.
pub(super) fn label(text: impl Into<SharedString>) -> Div {
    div()
        .text_size(px(13.))
        .line_height(px(18.))
        .font_weight(FontWeight::SEMIBOLD)
        .child(text.into())
}

/// A field round an input: 38 tall, white, a hairline that turns the blue and thicker with the
/// focus.
pub(super) fn field(focused: bool, look: Look) -> Div {
    let field = div()
        .h(px(38.))
        .px(px(12.))
        .flex()
        .items_center()
        .rounded(px(10.))
        .bg(look.card)
        .text_size(px(14.))
        .text_color(look.tk.ink)
        .cursor_text();
    if focused {
        field.border(px(1.5)).border_color(look.accent)
    } else {
        field.border_1().border_color(look.ring)
    }
}

/// The switch, in the window's blue when on.
pub(super) fn switch(id: impl Into<ElementId>, on: bool, look: Look) -> Switch {
    let mut tk = look.tk;
    tk.switch_on = look.accent;
    Switch::new(Ui::new(tk, text::FAMILY), id, on)
}
