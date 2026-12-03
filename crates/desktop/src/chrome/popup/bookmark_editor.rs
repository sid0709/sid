use gpui::{Context, Div, div, prelude::*, px, rgb};

use crate::{lively::Palette, window::BrowserWindow};

use super::{body, detail, row};

pub(super) fn bookmark_editor(
    browser: &BrowserWindow,
    title: &'static str,
    palette: Palette,
    cx: &Context<BrowserWindow>,
) -> Div {
    body(title, palette)
        .child(detail("Name", palette))
        .child(field(palette).child(browser.popup_input.clone()))
        .child(detail("Address", palette))
        .child(field(palette).child(browser.bookmark_url.clone()))
        .child(
            row("save-bookmark", "check", "Save", palette)
                .on_click(cx.listener(|view, _, window, cx| view.submit_popup(window, cx))),
        )
}

fn field(palette: Palette) -> Div {
    div()
        .mx(px(4.))
        .px(px(8.))
        .border_1()
        .border_color(rgb(palette.outline))
        .rounded(px(9.))
        .bg(rgb(palette.plate))
}
