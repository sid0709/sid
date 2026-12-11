use engine_cef::{Extension, ExtensionsPage};
use gpui::{AnyElement, Context, Div, FontWeight, SharedString, div, img, prelude::*, px, rgb};

use crate::{
    chrome::accent,
    icons::icon,
    lively::Palette,
    locale::{phrase, t},
    window::{
        BrowserWindow,
        extensions::access::{SiteAccess, host_of, site_access},
    },
};

use super::{
    super::Popup,
    rows::{actionable, menu_row},
};

/// The menu of the toolbar's puzzle piece, as Chrome's: the extensions by what they may do on the
/// site in front (full access, access asked for, none needed), each with its pin and its menu, the
/// one just installed at the top, and the ways to Chromium's manager and the Chrome Web Store.
pub(in crate::chrome::popup) fn extensions(
    browser: &BrowserWindow,
    palette: Palette,
    cx: &Context<BrowserWindow>,
) -> Div {
    let installed = browser.extension_bar.all();
    let regular = browser.profile_id.is_some();
    let running = engine_cef::chrome_style_active();
    let host = browser.tabs.active().and_then(|tab| host_of(&tab.address));
    let mut panel = div()
        .flex()
        .flex_col()
        .gap(px(10.))
        .px(px(12.))
        .pt(px(12.))
        .pb(px(8.))
        .child(heading(palette, cx));
    if let Some(added) = browser.extension_bar.just_added() {
        panel = panel.child(added_banner(browser, added, palette, cx));
    }
    if !regular {
        return panel.child(note(
            t("Extensions are available in regular profiles"),
            palette,
        ));
    }
    if !running {
        return panel
            .child(note(
                if cfg!(target_os = "linux") {
                    t("Extensions are not available on Linux yet.")
                } else {
                    t("Extensions need the Chrome runtime. Turn it on in Settings.")
                },
                palette,
            ))
            .when(!cfg!(target_os = "linux"), |panel| {
                panel.child(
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
            .child(footer(palette, cx));
    }
    if installed.is_empty() {
        panel = panel.child(note(
            t("None yet in this profile. Find extensions in the Chrome Web Store."),
            palette,
        ));
    }
    let groups = [
        (
            Some(SiteAccess::Full),
            "Full access",
            "These extensions can see and change information on this site.",
        ),
        (
            Some(SiteAccess::Requested),
            "Access requested",
            "To give an extension access to this site, click it.",
        ),
        (
            Some(SiteAccess::NotNeeded),
            "No access needed",
            "These extensions don't need to see and change information on this site.",
        ),
        (None, "Turned off", "Turn them on in Manage Extensions."),
    ];
    for (access, title, detail) in groups {
        let members: Vec<(usize, &Extension)> = installed
            .iter()
            .enumerate()
            .filter(|(_, extension)| match access {
                Some(access) => {
                    extension.enabled && site_access(extension, host.as_deref()) == access
                }
                None => !extension.enabled,
            })
            .collect();
        if members.is_empty() {
            continue;
        }
        panel = panel.child(
            div()
                .flex()
                .flex_col()
                .gap(px(2.))
                .child(section_heading(t(title), t(detail), palette))
                .children(
                    members
                        .into_iter()
                        .map(|(index, extension)| row(browser, index, extension, palette, cx)),
                ),
        );
    }
    panel.child(footer(palette, cx))
}

/// The menu's title and its close button.
fn heading(palette: Palette, cx: &Context<BrowserWindow>) -> Div {
    div()
        .flex()
        .items_center()
        .gap(px(8.))
        .pl(px(8.))
        .child(
            div()
                .flex_1()
                .text_size(px(15.))
                .font_weight(FontWeight::SEMIBOLD)
                .child(t("Extensions")),
        )
        .child(
            actionable(
                div()
                    .id("extensions-close")
                    .size(px(28.))
                    .flex()
                    .items_center()
                    .justify_center()
                    .rounded_full()
                    .child(icon("close", 13., palette.muted)),
                palette,
            )
            .on_click(super::listen(cx, |view, _, window, cx| {
                view.close_popup(window, cx)
            })),
        )
}

/// What a group of the menu is, and what it means.
fn section_heading(title: &'static str, detail: &'static str, palette: Palette) -> Div {
    div()
        .flex()
        .flex_col()
        .gap(px(1.))
        .px(px(8.))
        .pb(px(2.))
        .child(
            div()
                .text_size(px(13.))
                .font_weight(FontWeight::SEMIBOLD)
                .child(title),
        )
        .child(
            div()
                .text_size(px(12.))
                .line_height(px(16.))
                .text_color(rgb(palette.muted))
                .child(detail),
        )
}

/// Whether the extension's button can be on the toolbar: one with no popup page and no side panel
/// does something only where Sid's own engine presses it as Chrome does (`onClicked`).
pub(crate) fn can_pin(browser: &BrowserWindow, extension: &Extension) -> bool {
    extension.enabled
        && extension.has_action
        && (extension.popup.is_some()
            || extension.side_panel.is_some()
            || browser.engine.has_extension_actions())
}

fn picture(
    browser: &BrowserWindow,
    extension: &Extension,
    size: f32,
    palette: Palette,
) -> AnyElement {
    match extension
        .icon
        .as_deref()
        .and_then(|path| browser.extension_bar.icon(path))
    {
        Some(image) => img(image)
            .size(px(size))
            .flex_none()
            .rounded(px(4.))
            .into_any_element(),
        None => icon("extension", size, palette.muted)
            .flex_none()
            .into_any_element(),
    }
}

/// An extension: pressed, it does what its button does; its pin puts the button on the toolbar
/// or takes it off; its menu has the rest.
fn row(
    browser: &BrowserWindow,
    index: usize,
    extension: &Extension,
    palette: Palette,
    cx: &Context<BrowserWindow>,
) -> Div {
    let id = extension.id.clone();
    let pin_id = extension.id.clone();
    let pinned = extension.pinned;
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
                    .h(px(34.))
                    .flex()
                    .items_center()
                    .gap(px(10.))
                    .px(px(8.))
                    .rounded(px(10.))
                    .text_size(px(13.))
                    .when(!enabled, |row| row.opacity(0.5))
                    .child(picture(browser, extension, 18., palette))
                    .child(
                        div()
                            .flex_1()
                            .min_w_0()
                            .truncate()
                            .child(SharedString::from(extension.name.clone())),
                    ),
                palette,
            )
            .on_click(super::listen(cx, move |view, _, window, cx| {
                if enabled {
                    view.press_extension(id.clone(), window, cx)
                } else {
                    view.open_extensions(ExtensionsPage::Details(id.clone()), window, cx)
                }
            })),
        )
        .when(can_pin(browser, extension), |row| {
            row.child(
                round(("extension-pin", index), palette)
                    .child(icon(
                        "pin",
                        14.,
                        if pinned {
                            accent(palette)
                        } else {
                            palette.subtle
                        },
                    ))
                    .on_click(super::listen(cx, move |view, _, _, cx| {
                        view.engine.set_extension_pinned(&pin_id, !pinned);
                        view.refresh_extensions(true);
                        cx.notify();
                    })),
            )
        })
        .child(
            round(("extension-more", index), palette)
                .child(icon("more", 15., palette.muted))
                .on_click(super::listen(cx, move |view, _, window, cx| {
                    view.show_context_at_pointer(Popup::ExtensionMenu(index), window, cx)
                })),
        )
}

fn round(id: (&'static str, usize), palette: Palette) -> gpui::Stateful<Div> {
    actionable(
        div()
            .id(id)
            .flex_none()
            .size(px(30.))
            .flex()
            .items_center()
            .justify_center()
            .rounded_full(),
        palette,
    )
}

/// The extension just installed, named at the top of the menu as Chrome's bubble names it, with
/// its pin when its button can be on the toolbar.
fn added_banner(
    browser: &BrowserWindow,
    extension: &Extension,
    palette: Palette,
    cx: &Context<BrowserWindow>,
) -> Div {
    let pin_id = extension.id.clone();
    let offer_pin = can_pin(browser, extension) && !extension.pinned;
    div()
        .flex()
        .items_center()
        .gap(px(10.))
        .p(px(10.))
        .rounded(px(14.))
        .bg(crate::controls::faded(
            accent(palette),
            if palette.dark { 0x2e } else { 0x1a },
        ))
        .child(picture(browser, extension, 24., palette))
        .child(
            div()
                .flex_1()
                .min_w_0()
                .flex()
                .flex_col()
                .gap(px(1.))
                .child(
                    div()
                        .truncate()
                        .text_size(px(13.))
                        .font_weight(FontWeight::SEMIBOLD)
                        .child(phrase("{} was added", &[&extension.name])),
                )
                .child(
                    div()
                        .text_size(px(12.))
                        .line_height(px(16.))
                        .text_color(rgb(palette.muted))
                        .child(if offer_pin {
                            t("Pin it to keep its button on the toolbar.")
                        } else {
                            t("It works on the pages you open now.")
                        }),
                ),
        )
        .when(offer_pin, |banner| {
            banner.child(
                crate::controls::pill(
                    "extension-added-pin",
                    t("Pin"),
                    true,
                    true,
                    crate::controls::Tones::of(palette),
                )
                .on_click(super::listen(cx, move |view, _, _, cx| {
                    view.engine.set_extension_pinned(&pin_id, true);
                    view.refresh_extensions(true);
                    cx.notify();
                })),
            )
        })
}

/// The ways out of the menu: Chromium's manager and the Chrome Web Store.
fn footer(palette: Palette, cx: &Context<BrowserWindow>) -> Div {
    div()
        .flex()
        .flex_col()
        .pt(px(6.))
        .border_t_1()
        .border_color(rgb(palette.line))
        .children(
            [
                (
                    "extension-manage",
                    "gear",
                    "Manage Extensions",
                    ExtensionsPage::Manager,
                ),
                (
                    "extension-store",
                    "external",
                    "Chrome Web Store",
                    ExtensionsPage::Store,
                ),
            ]
            .map(|(id, glyph, label, page)| {
                actionable(menu_row(id, glyph, t(label), palette), palette)
                    .on_click(super::listen(cx, move |view, _, window, cx| {
                        view.open_extensions(page.clone(), window, cx)
                    }))
            }),
        )
}

fn note(text: &'static str, palette: Palette) -> Div {
    div()
        .px(px(8.))
        .py(px(4.))
        .text_size(px(12.5))
        .text_color(rgb(palette.muted))
        .child(text)
}
