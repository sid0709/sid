use design_tokens::{Tokens, radius, shadow};
use gpui::{Div, FontWeight, ObjectFit, Window, div, img, prelude::*, px};

use super::{BrowserWindow, tab_previews::Preview};
use crate::{chrome::popup::look::page_edge, lively::Palette, memory_size::format_bytes};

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
    // Windows: a maximized window's top row begins under the screen's edge.
    #[cfg(target_os = "windows")]
    let top = if horizontal { px(browser.top_edge) + top } else { top };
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
    let t = Tokens::of(palette.dark);
    let mut card = div()
        .absolute()
        .left(left)
        .top(top)
        .w(width)
        .rounded(radius::CARD)
        .overflow_hidden()
        .bg(t.card)
        .shadow(shadow(t.shadow_pop))
        .child(browser.viewport.capture_overlay(16, &shadow(t.shadow_pop)))
        .child(
            div()
                .px(px(14.))
                .py(px(10.))
                .child(
                    div()
                        .truncate()
                        .text_size(px(14.))
                        .line_height(px(20.))
                        .font_weight(FontWeight::SEMIBOLD)
                        .text_color(t.ink)
                        .child(tab.label().to_owned()),
                )
                .child(
                    div()
                        .truncate()
                        .text_size(px(12.))
                        .line_height(px(16.))
                        .text_color(t.ink_secondary)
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
        // Counted as the task manager's page counts, so the same tab reads the same on both.
        let mem = format_bytes(i64::try_from(memory).unwrap_or(i64::MAX));
        card = card.child(
            div()
                .px(px(14.))
                .py(px(9.))
                .text_size(px(12.))
                .line_height(px(16.))
                .text_color(t.ink_secondary)
                .child(format!("Memory usage · {mem}")),
        );
    }
    // The card hangs over the page, which would cover a ring round it: its edge is drawn inside the
    // cut, over its content, as every card over the page has it.
    Some(card.child(page_edge(f32::from(radius::CARD), palette)))
}
