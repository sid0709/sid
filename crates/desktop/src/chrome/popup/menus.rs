use browser_core::{GroupColor, NEW_TAB, SitePermission, TabId, site_origin};
use engine_cef::{MixedContent, PageCertificate};
use gpui::{Context, Div, div, prelude::*, px, rgb};

use crate::{
    chrome::{accent, tabs::group_tone, workspace_style},
    icons::icon,
    lively::Palette,
    window::BrowserWindow,
};

use super::{Popup, body, detail, icon_row, row, scroll};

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

/// The groups of tabs. A click on one open in this workspace goes to it, and a click on a saved
/// one opens it again; a tab can be put in a new group from here too.
pub(super) fn tab_groups(
    browser: &BrowserWindow,
    palette: Palette,
    cx: &Context<BrowserWindow>,
) -> Div {
    let open = open_groups(browser);
    let saved = &browser.profile.saved_groups;
    let target = browser
        .tabs
        .active()
        .filter(|tab| !tab.pinned)
        .map(|tab| tab.id);
    let dot = |color: GroupColor| {
        div()
            .size(px(10.))
            .flex_none()
            .rounded_full()
            .bg(rgb(group_tone(color)))
    };
    let mut panel = body("Tab Groups", palette);
    if open.is_empty() && saved.is_empty() {
        panel = panel.child(detail(
            "No groups yet. A group keeps related tabs together.",
            palette,
        ));
    }
    if !open.is_empty() {
        panel = panel.child(detail("In this workspace", palette)).child(
            scroll("open-groups").children(open.into_iter().enumerate().map(
                |(index, (name, color, count))| {
                    let label = format!("{name} · {count}");
                    icon_row(("open-group", index), dot(color), label, palette).on_click(
                        cx.listener(move |view, _, window, cx| {
                            if view.tabs.group_collapsed(&name) {
                                view.tabs.toggle_group(&name);
                            }
                            if let Some(id) = view.tabs.group_ids(&name).first().copied() {
                                view.activate(id, window, cx);
                            }
                            view.close_popup(window, cx);
                        }),
                    )
                },
            )),
        );
    }
    if !saved.is_empty() {
        panel = panel
            .child(detail("Saved", palette))
            .child(
                scroll("saved-groups").children(saved.iter().enumerate().map(|(index, group)| {
                    let label = format!("{} · {}", group.title, group.tabs.len());
                    icon_row(("saved-group", index), dot(group.color), label, palette).on_click(
                        cx.listener(move |view, _, window, cx| {
                            view.open_saved_group(index, window, cx)
                        }),
                    )
                })),
            );
    }
    panel.when_some(target, |panel, id| {
        panel.child(
            row("new-group", "plus", "Add This Tab to a New Group…", palette).on_click(
                cx.listener(move |view, _, window, cx| {
                    view.begin_input(Popup::GroupTab(id), "", window, cx)
                }),
            ),
        )
    })
}

/// The groups with tabs in this workspace, in the order of their first tab: the name, the
/// color, and how many tabs.
fn open_groups(browser: &BrowserWindow) -> Vec<(String, GroupColor, usize)> {
    let mut groups: Vec<(String, GroupColor, usize)> = Vec::new();
    for tab in browser.tabs.visible().filter(|tab| !tab.pinned) {
        let Some(group) = tab.group.as_deref() else {
            continue;
        };
        match groups.iter_mut().find(|(name, ..)| name == group) {
            Some((.., count)) => *count += 1,
            None => groups.push((group.to_owned(), tab.group_color, 1)),
        }
    }
    groups
}

pub(super) fn site(browser: &BrowserWindow, palette: Palette, cx: &Context<BrowserWindow>) -> Div {
    let Some(tab) = browser.tabs.active() else {
        return body("Site Information", palette);
    };
    if tab.address == NEW_TAB {
        return body("Sid Start Page", palette).child(detail("Built into Sid", palette));
    }
    let certificate = tab
        .address
        .starts_with("https://")
        .then(|| browser.engine.certificate(tab.id))
        .flatten();
    let security = if tab.address.starts_with("sid://") {
        "Built into Sid".to_owned()
    } else if tab.address.starts_with("https://") {
        certificate
            .as_ref()
            .map_or_else(|| "HTTPS".to_owned(), connection)
    } else {
        "Not secure: loaded without encryption (HTTP)".to_owned()
    };
    let host = url::Url::parse(&tab.address)
        .ok()
        .and_then(|url| url.host_str().map(str::to_owned));
    let address = tab.address.clone();
    let web = address.starts_with("http://") || address.starts_with("https://");
    let origin = web.then(|| site_origin(&address)).flatten();
    body(host.unwrap_or_else(|| "Site Information".into()), palette)
        .child(detail(security, palette))
        .children(
            certificate
                .map(|certificate| certificate_lines(&certificate, now_seconds()))
                .into_iter()
                .flatten()
                .map(|line| detail(line, palette)),
        )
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

/// How the page was fetched, as the panel's first line.
fn connection(certificate: &PageCertificate) -> String {
    match certificate.mixed {
        MixedContent::None => format!("Secure connection ({})", certificate.protocol),
        MixedContent::Shown => "Partly secure: images or media came without encryption".into(),
        MixedContent::Ran => "Not fully secure: scripts came without encryption".into(),
    }
}

/// The certificate's lines in the panel: who it names, who issued it, when it is valid.
fn certificate_lines(certificate: &PageCertificate, now: i64) -> Vec<String> {
    let mut lines = Vec::new();
    if !certificate.subject.is_empty() {
        lines.push(format!("Certificate issued to {}", certificate.subject));
    }
    if !certificate.issuer.is_empty() {
        lines.push(format!("Issued by {}", certificate.issuer));
    }
    let until = day(certificate.valid_until);
    lines.push(if now > certificate.valid_until {
        format!("Expired on {until}")
    } else if now < certificate.valid_from {
        format!("Not valid until {}", day(certificate.valid_from))
    } else {
        format!("Valid from {} to {until}", day(certificate.valid_from))
    });
    lines
}

fn day(seconds: i64) -> String {
    time::OffsetDateTime::from_unix_timestamp(seconds).map_or_else(
        |_| "an unknown date".into(),
        |moment| {
            format!(
                "{:04}-{:02}-{:02}",
                moment.year(),
                u8::from(moment.month()),
                moment.day()
            )
        },
    )
}

fn now_seconds() -> i64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_or(0, |since| since.as_secs() as i64)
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

#[cfg(test)]
mod tests {
    use super::*;

    fn certificate(mixed: MixedContent) -> PageCertificate {
        PageCertificate {
            subject: "example.com (Example Inc.)".into(),
            issuer: "R11 (Let's Encrypt)".into(),
            // 2026-01-01 and 2026-04-01.
            valid_from: 1_767_225_600,
            valid_until: 1_775_001_600,
            protocol: "TLS 1.3",
            mixed,
        }
    }

    #[test]
    fn the_panel_names_the_certificate_and_its_dates() {
        let lines = certificate_lines(&certificate(MixedContent::None), 1_770_000_000);
        assert_eq!(
            lines,
            [
                "Certificate issued to example.com (Example Inc.)",
                "Issued by R11 (Let's Encrypt)",
                "Valid from 2026-01-01 to 2026-04-01",
            ]
        );
        let expired = certificate_lines(&certificate(MixedContent::None), 1_780_000_000);
        assert_eq!(expired[2], "Expired on 2026-04-01");
    }

    #[test]
    fn unencrypted_content_is_named_in_the_first_line() {
        assert_eq!(
            connection(&certificate(MixedContent::None)),
            "Secure connection (TLS 1.3)"
        );
        assert!(connection(&certificate(MixedContent::Ran)).starts_with("Not fully secure"));
        assert!(connection(&certificate(MixedContent::Shown)).starts_with("Partly secure"));
    }
}
