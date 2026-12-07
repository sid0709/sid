use gpui::{Div, FontWeight, ObjectFit, Window, div, img, prelude::*, px, rgb};

use super::{BrowserWindow, tab_previews::Preview};
use crate::lively::Palette;

pub(super) fn render(
    browser: &BrowserWindow,
    preview: Preview,
    window: &Window,
    palette: Palette,
    horizontal: bool,
) -> Option<Div> {
    let tab = browser.tabs.iter().find(|tab| tab.id == preview.tab)?;
    let size = window.viewport_size();
    let width = px(300.).min(size.width - px(16.));
    let image_height = if preview.image.is_some() {
        px(165.)
    } else {
        px(0.)
    };
    let left = if horizontal {
        preview.anchor.x - width / 2.
    } else {
        browser
            .viewport
            .bounds()
            .map_or(preview.anchor.x + px(18.), |page| px(page.x as f32 + 3.))
    };
    let top = if horizontal {
        px(crate::chrome::tabs::horizontal_height() + 2.)
    } else {
        preview.anchor.y - px(16.)
    };
    let left = left
        .max(px(8.))
        .min((size.width - width - px(8.)).max(px(8.)));
    let top = top
        .max(px(4.))
        .min((size.height - image_height - px(123.)).max(px(4.)));
    let origin = url::Url::parse(&tab.address)
        .ok()
        .and_then(|url| url.host_str().map(str::to_owned))
        .unwrap_or_else(|| tab.address.clone());
    let mut card = div()
        .absolute()
        .left(left)
        .top(top)
        .w(width)
        .rounded(px(14.))
        .overflow_hidden()
        .border_1()
        .border_color(rgb(palette.outline))
        .bg(rgb(palette.surface))
        .shadow(palette.panel_lift())
        .child(browser.viewport.capture_overlay(14))
        .child(
            div()
                .px(px(13.))
                .py(px(10.))
                .child(
                    div()
                        .truncate()
                        .font_weight(FontWeight::SEMIBOLD)
                        .child(tab.label().to_owned()),
                )
                .child(
                    div()
                        .truncate()
                        .text_size(px(12.))
                        .text_color(rgb(palette.muted))
                        .child(origin),
                ),
        );
    if let Some(image) = preview.image {
        card = card.child(
            img(image)
                .w_full()
                .h(image_height)
                .object_fit(ObjectFit::Cover),
        );
    }
    if let Some(memory) = preview.memory {
        let mem = if memory >= 1_000_000_000 {
            format!("{:.1} GB", memory as f64 / 1_000_000_000.)
        } else {
            format!("{} MB", memory / 1_000_000)
        };
        card = card.child(
            div()
                .px(px(13.))
                .py(px(9.))
                .text_size(px(12.))
                .text_color(rgb(palette.muted))
                .child(format!("Memory usage · {mem}")),
        );
    }
    Some(card)
}
