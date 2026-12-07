use engine_cef::ExtensionsPage;
use gpui::{Context, Div, FontWeight, div, img, prelude::*, px, rgb};

use crate::{icons::icon, lively::Palette, locale::t, window::BrowserWindow};

use super::rows::{actionable, menu_row};

/// The menu of the toolbar's puzzle piece: every extension of the profile with a button to pin it
/// to the toolbar, and the ways to the Chrome Web Store and to Chromium's own manager.
pub(in crate::chrome::popup) fn extensions(
    browser: &BrowserWindow,
    palette: Palette,
    cx: &Context<BrowserWindow>,
) -> Div {
    let installed = browser.extension_bar.all();
    let regular = browser.profile_id.is_some();
    let running = engine_cef::chrome_style_active();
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
                .child(
                    div()
                        .font_weight(FontWeight::SEMIBOLD)
                        .child(t("Extensions")),
                )
                .child(
                    div()
                        .text_color(rgb(palette.muted))
                        .child(installed.len().to_string()),
                ),
        )
        .when(!regular, |panel| {
            panel.child(note(
                t("Extensions are available in regular profiles"),
                palette,
            ))
        })
        .when(regular && !running && cfg!(target_os = "linux"), |panel| {
            panel.child(note(
                t("Extensions are not available on Linux yet."),
                palette,
            ))
        })
        .when(regular && !running && !cfg!(target_os = "linux"), |panel| {
            panel
                .child(note(
                    t("Extensions need the Chrome runtime. Turn it on in Settings."),
                    palette,
                ))
                .child(
                    actionable(
                        menu_row(
                            "extension-runtime",
                            "gear",
                            t("Chrome runtime settings"),
                            palette,
                        ),
                        palette,
                    )
                    .on_click(super::listen(cx, |view, _, window, cx| {
                        view.open_builtin("sid://settings/extensions", window, cx)
                    })),
                )
        })
        .when(regular && running && installed.is_empty(), |panel| {
            panel.child(note(
                t("None yet in this profile. Find extensions in the Chrome Web Store."),
                palette,
            ))
        })
        .children(installed.iter().enumerate().map(|(index, extension)| {
            let id = extension.id.clone();
            let pin_id = extension.id.clone();
            let pinned = extension.pinned;
            // A button with no popup page does something only where Sid's own engine can press it
            // as Chrome does (`onClicked`); elsewhere it would only open the extension's details.
            let can_pin = extension.enabled
                && extension.has_action
                && (extension.popup.is_some() || browser.engine.has_extension_actions());
            let picture = match extension
                .icon
                .as_deref()
                .and_then(|path| browser.extension_bar.icon(path))
            {
                Some(image) => img(image)
                    .size(px(16.))
                    .flex_none()
                    .rounded(px(3.))
                    .into_any_element(),
                None => icon("extension", 16., palette.muted).into_any_element(),
            };
            let enabled = extension.enabled;
            div()
                .flex()
                .items_center()
                .gap(px(2.))
                .child(
                    actionable(
                        div()
                            .id(("extension-row", index))
                            .flex_1()
                            .min_w_0()
                            .h(px(30.))
                            .flex()
                            .items_center()
                            .gap(px(8.))
                            .px(px(9.))
                            .rounded(px(10.))
                            .text_size(px(13.))
                            .when(!enabled, |row| row.opacity(0.5))
                            .child(picture)
                            .child(
                                div()
                                    .flex_1()
                                    .min_w_0()
                                    .truncate()
                                    .child(extension.name.clone()),
                            )
                            .when(!enabled, |row| {
                                row.child(
                                    div()
                                        .flex_none()
                                        .text_size(px(11.))
                                        .text_color(rgb(palette.subtle))
                                        .child(t("Off")),
                                )
                            }),
                        palette,
                    )
                    .on_click(super::listen(cx, move |view, _, window, cx| {
                        view.press_extension(id.clone(), window, cx)
                    })),
                )
                .when(can_pin, |row| {
                    row.child(
                        actionable(
                            div()
                                .id(("extension-pin", index))
                                .flex_none()
                                .size(px(28.))
                                .flex()
                                .items_center()
                                .justify_center()
                                .rounded_full()
                                .child(icon(
                                    "pin",
                                    14.,
                                    if pinned { palette.ink } else { palette.subtle },
                                )),
                            palette,
                        )
                        .on_click(super::listen(
                            cx,
                            move |view, _, window, cx| {
                                view.engine.set_extension_pinned(&pin_id, !pinned);
                                view.refresh_extensions(true);
                                view.close_popup(window, cx);
                            },
                        )),
                    )
                })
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
                    actionable(menu_row(id, glyph, t(label), palette), palette).on_click(
                        super::listen(cx, move |view, _, window, cx| {
                            view.open_extensions(page.clone(), window, cx)
                        }),
                    )
                }),
            )
        })
}

fn note(text: &'static str, palette: Palette) -> Div {
    div()
        .px(px(8.))
        .py(px(6.))
        .text_color(rgb(palette.muted))
        .child(text)
}
