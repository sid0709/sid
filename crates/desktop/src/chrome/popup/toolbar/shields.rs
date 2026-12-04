use gpui::{Context, Div, FontWeight, div, prelude::*, px, rgb};

use crate::{chrome, icons::icon, lively::Palette, window::BrowserWindow};

use super::rows::{actionable, menu_row};

pub(crate) fn shields_glyph(browser: &BrowserWindow) -> &'static str {
    let settings = &browser.profile.preferences.web.shields;
    if settings.enabled
        && browser
            .tabs
            .active()
            .is_some_and(|tab| !settings.allows(&tab.address))
    {
        "shield"
    } else {
        "shield-off"
    }
}

pub(in crate::chrome::popup) fn shields(
    browser: &BrowserWindow,
    palette: Palette,
    cx: &Context<BrowserWindow>,
) -> Div {
    let settings = &browser.profile.preferences.web.shields;
    let address = browser
        .tabs
        .active()
        .map(|tab| tab.address.as_str())
        .unwrap_or("");
    let host = browser_core::shield_host(address);
    let blocked = settings.enabled && !settings.allows(address);
    let description = match &host {
        None => "Nothing to block on this page.",
        Some(_) if blocked => "Blocking ads and trackers on this site.",
        Some(_) if settings.enabled => "Ads and trackers are allowed on this site.",
        Some(_) => "Ad and tracker blocking is off.",
    };
    div()
        .flex()
        .flex_col()
        .gap(px(5.))
        .p(px(12.))
        .child(
            div()
                .flex()
                .gap(px(10.))
                .items_center()
                .px(px(8.))
                .py(px(6.))
                .child(icon(shields_glyph(browser), 21., chrome::accent(palette)))
                .child(
                    div()
                        .flex()
                        .flex_col()
                        .child(div().font_weight(FontWeight::SEMIBOLD).child("Shields"))
                        .child(div().text_color(rgb(palette.muted)).child(description)),
                ),
        )
        .when_some(
            host.filter(|host| {
                settings.enabled && (blocked || settings.allowed_sites.contains(host))
            }),
            |panel, host| {
                panel.child(
                    actionable(
                        menu_row(
                            "shields-site",
                            if blocked { "shield-off" } else { "shield" },
                            if blocked {
                                "Allow ads and trackers here"
                            } else {
                                "Block again on this site"
                            },
                            palette,
                        ),
                        palette,
                    )
                    .on_click(cx.listener(move |view, _, window, cx| {
                        let settings = &mut view.profile.preferences.web.shields;
                        if blocked {
                            settings.allowed_sites.insert(host.clone());
                        } else {
                            settings.allowed_sites.remove(&host);
                        }
                        view.engine
                            .set_web_preferences(&view.profile.preferences.web);
                        view.save_profile();
                        view.close_popup(window, cx);
                        view.reload(false);
                    })),
                )
            },
        )
        .child(
            actionable(
                menu_row("shields-settings", "gear", "Shields Settings…", palette),
                palette,
            )
            .on_click(cx.listener(|view, _, window, cx| {
                view.open_builtin(
                    "sid://settings/privacy?find=Block+ads+and+trackers",
                    window,
                    cx,
                );
            })),
        )
}
