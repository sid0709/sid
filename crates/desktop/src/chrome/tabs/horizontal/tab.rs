use gpui::{Context, Div, Stateful, div, prelude::*, px, rgb};

use crate::{lively::Palette, toolbar::close_button, window::BrowserWindow};

use super::super::{
    VisualTab, audio_button, group_tone, tab_close, tab_control, tab_hover, tab_icon, tab_title,
};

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
    tab_control(
        tab,
        selected,
        slot.closing,
        browser.tabs.is_selected(tab.id),
        palette,
        cx,
    )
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
        .when(tab.audible || tab.muted, |row| {
            row.child(audio_button(tab, palette, cx))
        })
        .when(title, |row| {
            row.child(tab_title(tab, selected, palette).flex_1().min_w_0())
        })
        .when_some(tab.group.as_ref(), |row, _| {
            row.child(
                div()
                    .absolute()
                    .left(px(10.))
                    .right(px(10.))
                    .bottom(px(0.))
                    .h(px(3.))
                    .rounded(px(2.))
                    .bg(rgb(group_tone(tab.group_color))),
            )
        })
        .when(close, |row| {
            if slot.closing {
                row.child(close_button(palette))
            } else {
                row.child(tab_close(tab.id, selected, hover, palette, cx))
            }
        })
}
