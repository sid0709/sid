use engine_cef::ExtensionsPage;
use gpui::{Context, Div, FontWeight, div, prelude::*, px, rgb};

use crate::{icons::icon, lively::Palette, window::BrowserWindow};

use super::rows::{actionable, menu_row};

pub(in crate::chrome::popup) fn extensions(
    browser: &BrowserWindow,
    palette: Palette,
    cx: &Context<BrowserWindow>,
) -> Div {
    let installed = browser.engine.installed_extensions();
    let regular = browser.profile_id.is_some();
    div()
        .flex()
        .flex_col()
        .gap(px(4.))
        .p(px(12.))
        .child(
            div()
                .flex()
                .items_center()
                .gap(px(8.))
                .px(px(8.))
                .py(px(4.))
                .child(icon("extension", 17., palette.ink))
                .child(div().font_weight(FontWeight::SEMIBOLD).child("Extensions"))
                .child(
                    div()
                        .text_color(rgb(palette.muted))
                        .child(installed.len().to_string()),
                ),
        )
        .when(installed.is_empty(), |panel| {
            panel.child(
                div()
                    .px(px(8.))
                    .py(px(6.))
                    .text_color(rgb(palette.muted))
                    .child(if regular {
                        "None yet in this profile. Find extensions in the Chrome Web Store."
                    } else {
                        "Extensions are available in regular profiles."
                    }),
            )
        })
        .children(installed.into_iter().enumerate().map(|(index, extension)| {
            actionable(
                menu_row(
                    ("extension-details", index),
                    "extension",
                    extension.name,
                    palette,
                ),
                palette,
            )
            .on_click(cx.listener(move |view, _, window, cx| {
                view.open_extensions(ExtensionsPage::Details(extension.id.clone()), window, cx);
            }))
        }))
        .when(regular, |panel| {
            panel.children(
                [
                    (
                        "extension-store",
                        "external",
                        "Chrome Web Store",
                        ExtensionsPage::Store,
                    ),
                    (
                        "extension-manage",
                        "gear",
                        "Manage Extensions",
                        ExtensionsPage::Manager,
                    ),
                    (
                        "extension-shortcuts",
                        "controls",
                        "Keyboard Shortcuts",
                        ExtensionsPage::Shortcuts,
                    ),
                ]
                .map(|(id, glyph, label, page)| {
                    actionable(menu_row(id, glyph, label, palette), palette).on_click(cx.listener(
                        move |view, _, window, cx| view.open_extensions(page.clone(), window, cx),
                    ))
                }),
            )
        })
}
