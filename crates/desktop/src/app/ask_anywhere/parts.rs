//! The pieces the box is drawn from: the chip for the page the question goes to, key caps, the
//! suggestions shown before anything is asked, the working line and the buttons under an answer.

use std::{sync::Arc, time::Duration};

use gpui::{
    Animation, AnimationExt as _, AnyElement, Div, FontWeight, RenderImage, SharedString, Stateful,
    Transformation, div, img, percentage, prelude::*, px, rgb, rgba,
};

use crate::{
    icons::{icon, site_icon},
    lively::{MEDIUM, Palette},
    locale::t,
};

/// The questions offered before anything is asked; a press puts one in the field.
pub(super) const SUGGESTIONS: [&str; 3] = [
    "Summarize the page open in Sid",
    "List the key points as bullets",
    "Explain this page simply",
];

/// The page in Sid's window that the question goes to.
#[derive(Clone)]
pub(super) struct Target {
    pub(super) title: SharedString,
    pub(super) address: String,
    pub(super) icon: Option<Arc<RenderImage>>,
}

/// The hairline around the box and between its parts.
pub(super) fn hairline(palette: Palette) -> gpui::Rgba {
    rgba(if palette.dark { 0xffffff1f } else { 0x0000001a })
}

/// The box's plane: the surface, a touch more solid than a sheet.
pub(super) fn plane(palette: Palette) -> u32 {
    if palette.dark { 0x1f1f23 } else { 0xfdfdfe }
}

/// A key cap, as macOS draws them in menus: ↩, esc.
pub(super) fn key_cap(label: &'static str, palette: Palette) -> Div {
    div()
        .h(px(20.))
        .min_w(px(20.))
        .px(px(6.))
        .flex()
        .items_center()
        .justify_center()
        .rounded(px(5.))
        .bg(rgb(palette.wash))
        .border_1()
        .border_color(hairline(palette))
        .text_size(px(11.))
        .font_weight(MEDIUM)
        .text_color(rgb(palette.muted))
        .child(label)
}

/// A key cap with what it does beside it.
pub(super) fn key_hint(cap: &'static str, does: &'static str, palette: Palette) -> Div {
    div()
        .flex()
        .items_center()
        .gap(px(6.))
        .text_size(px(12.))
        .text_color(rgb(palette.tertiary()))
        .child(key_cap(cap, palette))
        .child(t(does))
}

/// Where the question goes: the page's icon and title, or why there is nowhere to ask.
pub(super) fn target_chip(target: Option<&Target>, palette: Palette) -> Div {
    let chip = div()
        .min_w_0()
        .flex()
        .items_center()
        .gap(px(7.))
        .text_size(px(12.))
        .text_color(rgb(palette.tertiary()));
    let Some(target) = target else {
        return chip.child(icon("warning", 13., palette.amber)).child(
            div()
                .truncate()
                .child(t("No Sid window can take questions")),
        );
    };
    let glyph = match &target.icon {
        Some(image) => img(image.clone())
            .size(px(14.))
            .flex_none()
            .into_any_element(),
        None => site_icon(&target.address, 14., palette.muted, palette.dark),
    };
    chip.child(div().flex_none().child(t("Asks Sid about")))
        .child(glyph)
        .child(
            div()
                .min_w_0()
                .truncate()
                .font_weight(MEDIUM)
                .text_color(rgb(palette.muted))
                .child(target.title.clone()),
        )
}

/// One suggestion row: a sparkle of the accent, the words, and the return key at the end on hover.
pub(super) fn suggestion(
    index: usize,
    text: &'static str,
    accent: u32,
    palette: Palette,
) -> Stateful<Div> {
    let group: SharedString = format!("ask-suggestion-{index}").into();
    div()
        .id(("ask-suggestion", index))
        .group(group.clone())
        .h(px(36.))
        .px(px(10.))
        .flex()
        .items_center()
        .gap(px(10.))
        .rounded(px(9.))
        .cursor_pointer()
        .hover(|row| row.bg(rgb(palette.wash)))
        .child(
            div()
                .size(px(24.))
                .flex_none()
                .flex()
                .items_center()
                .justify_center()
                .rounded(px(7.))
                .bg(rgba((accent << 8) | 0x1f))
                .child(icon("research", 13., accent)),
        )
        .child(
            div()
                .flex_1()
                .min_w_0()
                .truncate()
                .text_size(px(14.))
                .child(t(text)),
        )
        .child(
            div()
                .opacity(0.)
                .group_hover(group, |cap| cap.opacity(1.))
                .child(key_cap("↩", palette)),
        )
}

/// "Sid is working…" with a turning ring, and what Sid is doing now under it.
pub(super) fn working(doing: Option<String>, accent: u32, palette: Palette) -> AnyElement {
    div()
        .flex()
        .items_start()
        .gap(px(12.))
        .child(
            div()
                .size(px(28.))
                .flex_none()
                .flex()
                .items_center()
                .justify_center()
                .rounded_full()
                .bg(rgba((accent << 8) | 0x1f))
                .child(icon("spinner", 15., accent).with_animation(
                    "ask-anywhere-spinner",
                    Animation::new(Duration::from_millis(900)).repeat(),
                    |ring, turn| ring.with_transformation(Transformation::rotate(percentage(turn))),
                )),
        )
        .child(
            div()
                .flex_1()
                .min_w_0()
                .flex()
                .flex_col()
                .gap(px(3.))
                .pt(px(4.))
                .child(
                    div()
                        .text_size(px(14.))
                        .font_weight(FontWeight::SEMIBOLD)
                        .child(t("Sid is working…")),
                )
                .children(doing.map(|doing| {
                    div()
                        .text_size(px(13.))
                        .text_color(rgb(palette.muted))
                        .truncate()
                        .child(doing)
                })),
        )
        .into_any_element()
}

/// A line that says how things stand, with a mark of its colour: amber when Sid waits for the
/// person, muted when it stopped.
pub(super) fn status(text: &'static str, glyph: &'static str, color: u32, palette: Palette) -> Div {
    div()
        .flex()
        .items_center()
        .gap(px(10.))
        .text_size(px(14.))
        .text_color(rgb(palette.ink))
        .child(
            div()
                .size(px(28.))
                .flex_none()
                .flex()
                .items_center()
                .justify_center()
                .rounded_full()
                .bg(rgba((color << 8) | 0x24))
                .child(icon(glyph, 14., color)),
        )
        .child(t(text))
}

/// The filled button: Open in Sid.
pub(super) fn primary(
    id: &'static str,
    label: &'static str,
    accent: u32,
    palette: Palette,
) -> Stateful<Div> {
    div()
        .id(id)
        .h(px(30.))
        .px(px(14.))
        .flex()
        .items_center()
        .gap(px(6.))
        .rounded_full()
        .bg(rgb(accent))
        .shadow(palette.button_lift(accent, 0.3))
        .hover(|button| button.opacity(0.9))
        .cursor_pointer()
        .text_size(px(13.))
        .font_weight(FontWeight::SEMIBOLD)
        .text_color(rgb(0xffffff))
        .child(icon("external", 12., 0xffffff))
        .child(t(label))
}

/// The quiet button beside it: Copy.
pub(super) fn quiet(
    id: &'static str,
    glyph: &'static str,
    label: &'static str,
    palette: Palette,
) -> Stateful<Div> {
    div()
        .id(id)
        .h(px(30.))
        .px(px(12.))
        .flex()
        .items_center()
        .gap(px(6.))
        .rounded_full()
        .border_1()
        .border_color(hairline(palette))
        .hover(|button| button.bg(rgb(palette.wash)))
        .cursor_pointer()
        .text_size(px(13.))
        .font_weight(MEDIUM)
        .text_color(rgb(palette.ink))
        .child(icon(glyph, 12., palette.muted))
        .child(t(label))
}
