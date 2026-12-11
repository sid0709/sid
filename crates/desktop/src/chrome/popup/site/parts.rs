//! The pieces the pages of the site panel are made of.

use super::*;

pub(super) fn shell(palette: Palette) -> Div {
    div()
        .flex()
        .flex_col()
        .gap(px(2.))
        .p(px(6.))
        .text_color(rgb(palette.ink))
}

/// The top of a page of the panel: the site's name, with a way back on the pages the panel opens.
/// The panel draws its own button to close it over the right end.
pub(super) fn header(
    title: impl Into<SharedString>,
    back: bool,
    palette: Palette,
    cx: &Context<BrowserWindow>,
) -> Div {
    div()
        .h(px(36.))
        .flex()
        .items_center()
        .gap(px(4.))
        .pl(px(if back { 4. } else { 10. }))
        .pr(px(34.))
        .text_size(px(13.))
        .font_weight(FontWeight::SEMIBOLD)
        .when(back, |header| {
            header.child(
                round_button("site-back", 26., palette, true)
                    .child(icon("back", 12., palette.muted))
                    .on_click(
                        cx.listener(|view, _, _, cx| view.show_site_page(SitePage::Main, cx)),
                    ),
            )
        })
        .child(div().min_w_0().truncate().child(title.into()))
}

/// What a page of the panel other than the first is about, over its lines.
pub(super) fn page_title(glyph: &'static str, title: &'static str, tint: u32) -> Div {
    div()
        .flex()
        .items_center()
        .gap(px(10.))
        .px(px(10.))
        .py(px(6.))
        .text_size(px(13.))
        .font_weight(FontWeight::SEMIBOLD)
        .child(icon(glyph, 16., tint).flex_none())
        .child(div().min_w_0().child(title))
}

/// A row of the panel: a mark, a label, and what goes at the end (a chevron, or a switch).
pub(super) fn entry(
    id: impl Into<ElementId>,
    glyph: &'static str,
    label: impl Into<SharedString>,
    tint: u32,
    palette: Palette,
) -> Stateful<Div> {
    div()
        .id(id)
        .h(px(38.))
        .flex_none()
        .flex()
        .items_center()
        .gap(px(10.))
        .px(px(10.))
        .rounded(px(10.))
        .text_size(px(13.))
        .text_color(rgb(palette.ink))
        .child(icon(glyph, 16., tint).flex_none())
        .child(div().flex_1().min_w_0().truncate().child(label.into()))
}

/// A row that does something when it is pressed.
pub(super) fn link(row: Stateful<Div>, palette: Palette) -> Stateful<Div> {
    row.cursor_pointer()
        .hover(move |style| style.bg(rgb(palette.wash)))
}

pub(super) fn chevron(palette: Palette) -> impl IntoElement {
    icon("next", 10., palette.subtle)
}
