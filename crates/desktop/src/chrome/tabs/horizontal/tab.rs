use gpui::{Context, Div, Stateful, prelude::*, px, rgb};

use crate::{lively::Palette, toolbar::close_button, window::BrowserWindow};

use super::super::{VisualTab, tab_close, tab_control, tab_hover, tab_icon, tab_title};

pub(super) fn render(
    slot: &VisualTab,
    browser: &BrowserWindow,
    show_ring: bool,
    width: f32,
    palette: Palette,
    cx: &Context<BrowserWindow>,
) -> Stateful<Div> {
    let tab = &slot.tab;
    let selected = slot.selected;
    let close = !tab.pinned && (selected || width >= 96.) && width >= 50.;
    let title = !tab.pinned && width >= if close { 85. } else { 44. };
    let hover = tab_hover(tab.id);
    let glyph = tab_icon(tab, browser, 15., palette.muted, palette, show_ring);
    tab_control(tab, selected, slot.closing, palette, cx)
        .group(hover.clone())
        .flex_none()
        .w(px(width))
        .h(px(34.))
        .rounded(px(12.))
        .when(selected, |row| {
            row.border_1()
                .border_color(rgb(palette.line))
                .shadow(palette.tab_lift())
        })
        .when(slot.extent < 1., |row| {
            row.overflow_hidden().opacity(slot.extent)
        })
        .gap(px(if title { 8. } else { 4. }))
        .when(!title, |row| row.justify_center())
        .when(title, |row| {
            row.pl(px(10.)).pr(px(if close { 4. } else { 10. }))
        })
        .child(glyph)
        .when(title, |row| {
            row.child(tab_title(tab, selected, palette).flex_1().min_w_0())
        })
        .when(close, |row| {
            if slot.closing {
                row.child(close_button(palette))
            } else {
                row.child(tab_close(tab.id, selected, hover, palette, cx))
            }
        })
}
