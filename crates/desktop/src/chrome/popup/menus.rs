use browser_core::{NEW_TAB, SitePermission, TabId, site_origin};
use gpui::{Context, Div, div, prelude::*};

use crate::{
    chrome::{accent, workspace_style},
    icons::icon,
    lively::Palette,
    window::BrowserWindow,
};

use super::{Popup, body, detail, row, scroll};

pub(super) fn close_related(
    browser: &mut BrowserWindow,
    id: TabId,
    to_right: bool,
    window: &mut gpui::Window,
    cx: &mut Context<BrowserWindow>,
) {
    let tabs = browser.tabs.related_to_close(id, to_right);
    browser.activate(id, window, cx);
    for tab in tabs {
        browser.close(tab, window, cx);
    }
}

pub(super) fn workspaces(
    browser: &BrowserWindow,
    palette: Palette,
    cx: &Context<BrowserWindow>,
) -> Div {
    body("Workspaces", palette)
        .child(
            scroll("workspace-list").children(browser.workspace_names().enumerate().map(
                |(index, label)| {
                    let (glyph, _) = workspace_style(index);
                    row(("workspace", index), glyph, label.to_owned(), palette)
                        .child(div().flex_1())
                        .when(index == browser.tabs.workspace(), |row| {
                            row.child(icon("check", 14., accent(palette)))
                        })
                        .on_click(cx.listener(move |view, _, window, cx| {
                            view.switch_workspace(index, window, cx)
                        }))
                },
            )),
        )
        .child(
            row("create-workspace", "plus", "New Workspace…", palette).on_click(cx.listener(
                |view, _, window, cx| view.begin_input(Popup::AddWorkspace, "", window, cx),
            )),
        )
}

pub(super) fn site(browser: &BrowserWindow, palette: Palette, cx: &Context<BrowserWindow>) -> Div {
    let Some(tab) = browser.tabs.active() else {
        return body("Site Information", palette);
    };
    if tab.address == NEW_TAB {
        return body("Sid Start Page", palette).child(detail("Built into Sid", palette));
    }
    let security = if tab.address.starts_with("sid://") {
        "Built into Sid"
    } else if tab.address.starts_with("https://") {
        "HTTPS"
    } else {
        "HTTP"
    };
    let host = url::Url::parse(&tab.address)
        .ok()
        .and_then(|url| url.host_str().map(str::to_owned));
    let address = tab.address.clone();
    let web = address.starts_with("http://") || address.starts_with("https://");
    let origin = web.then(|| site_origin(&address)).flatten();
    body(host.unwrap_or_else(|| "Site Information".into()), palette)
        .child(detail(security, palette))
        .child(
            row("site-copy-address", "link", "Copy Address", palette).on_click(cx.listener(
                |view, _, window, cx| {
                    view.copy_address(cx);
                    view.close_popup(window, cx);
                },
            )),
        )
        .child(
            row(
                "site-copy-clean-address",
                "link",
                "Copy Clean Link",
                palette,
            )
            .on_click(cx.listener(|view, _, window, cx| {
                view.copy_clean_address(cx);
                view.close_popup(window, cx);
            })),
        )
        .when(web, |panel| {
            panel.child(
                row("site-qr", "zoom", "Create QR Code…", palette).on_click(cx.listener(
                    move |view, _, window, cx| {
                        view.close_popup(window, cx);
                        view.show_qr(&address, window, cx);
                    },
                )),
            )
        })
        .when_some(origin, |panel, origin| {
            site_controls(panel, browser, origin, palette, cx)
        })
}

const SITE_PERMISSIONS: [(SitePermission, &str); 4] = [
    (SitePermission::Location, "Location"),
    (SitePermission::Camera, "Camera"),
    (SitePermission::Microphone, "Microphone"),
    (SitePermission::Notifications, "Notifications"),
];

/// The permissions and cookies of a site, each of which can be changed from the panel.
fn site_controls(
    mut panel: Div,
    browser: &BrowserWindow,
    origin: String,
    palette: Palette,
    cx: &Context<BrowserWindow>,
) -> Div {
    let rule = browser.profile.site_preferences.rules.get(&origin);
    for (index, (kind, label)) in SITE_PERMISSIONS.into_iter().enumerate() {
        let state = match rule.and_then(|rule| rule.permissions.get(&kind).copied()) {
            None => "Ask",
            Some(true) => "Allow",
            Some(false) => "Block",
        };
        let origin = origin.clone();
        panel = panel.child(
            row(
                ("site-permission", index),
                "sliders",
                format!("{label}: {state}"),
                palette,
            )
            .on_click(cx.listener(move |view, _, _, cx| {
                view.cycle_site_permission(origin.clone(), kind, cx)
            })),
        );
    }
    let blocks = browser.profile.preferences.web.block_third_party_cookies;
    let allowed = browser
        .profile
        .site_preferences
        .cookie_exceptions
        .contains(&origin);
    let cookies = if !blocks {
        "Third-party cookies: allowed"
    } else if allowed {
        "Third-party cookies: allowed here"
    } else {
        "Third-party cookies: blocked"
    };
    panel.child(
        row("site-cookies", "globe", cookies, palette).when(blocks, |item| {
            item.on_click(
                cx.listener(move |view, _, _, cx| view.toggle_cookie_exception(origin.clone(), cx)),
            )
        }),
    )
}
