//! Settings > Site Settings in GPUI: the profile whose choices these are, the camera and the
//! microphone, autoplay, what pages may do on every site, what a site that asks is answered, the
//! sites with their own choices or zoom, and every site of the profile, searched as typed. A site's
//! own page is `content_site.rs`.

use std::collections::BTreeSet;

use browser_core::{SitePermission, site_origin};
use design_ui::Choice;
use gpui::{AnyElement, Context, SharedString, prelude::*, px};

use super::{
    Look,
    choices::chips,
    content_site::{self, permission_controls, site_address, site_of, zoom_controls},
    parts::{button, card, group, link_row, row},
    wire::{
        button_row, chips_row, confirm_sheet, form_field, go, open_sheet, send, set, switch_row,
    },
};
use crate::{
    app::{
        permission_guide::{self, Access},
        system_pane::SystemPane,
    },
    locale::{phrase, t},
    pages::PageSnapshot,
    window::{BrowserWindow, SettingsForm},
};

/// The question before every site's choices go.
const FORGET_ALL: &str = "site-forget-all";
/// The search over every site, typed in a form of its own that is never sent.
const FILTER: &str = "site-filter";

/// The value a switch-like choice sends for `enabled`.
fn on(enabled: bool) -> &'static str {
    if enabled { "on" } else { "off" }
}

pub(super) fn render(
    snap: &PageSnapshot,
    look: &Look,
    cx: &Context<BrowserWindow>,
) -> Vec<AnyElement> {
    if let Some(origin) = site_of(look.address) {
        return content_site::render(snap, look, cx, &origin);
    }
    let (tk, medium) = (look.tk, look.medium);
    let mut cards = vec![
        card(
            tk,
            vec![row(
                tk,
                medium,
                phrase("Choices of the profile {}", &[&snap.profile_name]),
                Some(t("Each profile keeps its own site choices.").into()),
                Vec::new(),
            )],
        )
        .into_any_element(),
        devices(look, cx),
    ];
    if !snap.guest {
        cards.push(
            card(
                tk,
                vec![switch_row(
                    look,
                    cx,
                    "block-autoplay",
                    (
                        "Block autoplay",
                        Some(t("Video and sound play only after you click or type on the page. For every profile; applies when Sid starts again.").into()),
                    ),
                    snap.block_autoplay,
                )],
            )
            .into_any_element(),
        );
    }
    cards.push(every_page(snap, look, cx));
    cards.push(when_asked(snap, look, cx));
    cards.push(exceptions(snap, look, cx));
    cards.push(zoom(snap, look, cx));
    cards.push(all_sites(snap, look, cx));
    cards
}

/// The camera and the microphone, which the system lets Sid use or not.
fn devices(look: &Look, cx: &Context<BrowserWindow>) -> AnyElement {
    let system = cfg!(any(target_os = "macos", target_os = "windows"));
    let rows = [
        ("Camera", "camera", SystemPane::Camera),
        ("Microphone", "microphone", SystemPane::Microphone),
    ]
    .into_iter()
    .map(|(title, key, pane)| {
            // Until macOS has been asked, Sid is in none of its lists, so the button asks it (its question lets Sid
            // in); after that it opens System Settings, with the guide under it while Sid is kept out.
            let label = if permission_guide::access(pane) == Some(Access::Unasked) {
                t("Allow")
            } else {
                t("Open System Settings")
            };
            let controls = if system {
                vec![
                    button(
                        look.tk,
                        look.medium,
                        SharedString::from(format!("system-pane-{key}")),
                        label,
                        set(cx, "system-pane", key),
                    )
                    .into_any_element(),
                ]
            } else {
                Vec::new()
            };
            row(
                look.tk,
                look.medium,
                t(title),
                Some(t("Sites ask before they use it, and choose the device then. Whether Sid may use it at all is set in the system.").into()),
                controls,
            )
        })
        .collect();
    card(look.tk, rows).into_any_element()
}

/// What pages may do on every site without asking.
fn every_page(snap: &PageSnapshot, look: &Look, cx: &Context<BrowserWindow>) -> AnyElement {
    let mut rows = vec![row(
        look.tk,
        look.medium,
        t("On every page"),
        Some(t("What sites may do without asking. A site with its own choice keeps it.").into()),
        Vec::new(),
    )];
    for (label, key, enabled) in [
        ("JavaScript", "javascript", snap.site.javascript),
        ("Images", "images", snap.site.images),
        ("Pop-ups and redirects", "popups", snap.site.popups),
    ] {
        rows.push(chips_row(
            look,
            cx,
            key,
            (label, None),
            &[("on", "Allow"), ("off", "Don’t allow")],
            on(enabled),
            snap.guest,
        ));
    }
    rows.push(chips_row(
        look,
        cx,
        "pdf",
        (
            "PDF documents",
            Some(
                t("Download saves a PDF to your download folder instead of showing it in the tab.")
                    .into(),
            ),
        ),
        &[("off", "Open in Sid"), ("on", "Download")],
        on(snap.site.download_pdf),
        false,
    ));
    card(look.tk, rows).into_any_element()
}

/// What a site that asks for a permission is answered: ask each time, or block.
fn when_asked(snap: &PageSnapshot, look: &Look, cx: &Context<BrowserWindow>) -> AnyElement {
    let (tk, medium) = (look.tk, look.medium);
    if snap.guest {
        return card(
            tk,
            vec![row(
                tk,
                medium,
                t("Guest permissions"),
                Some(t("Browser-wide permission defaults use Chromium’s guest settings.").into()),
                Vec::new(),
            )],
        )
        .into_any_element();
    }
    let mut rows = vec![row(
        tk,
        medium,
        t("When a site asks"),
        Some(
            t("Ask each time or block without asking. A site with its own choice keeps it.").into(),
        ),
        Vec::new(),
    )];
    for (kind, key, label) in SitePermission::ALL {
        let allow = if kind == SitePermission::Sound {
            "Allow"
        } else {
            "Ask"
        };
        let blocked = snap.site.blocked.contains(&kind);
        let choices = [("on", allow, !blocked), ("off", "Don’t allow", blocked)]
            .into_iter()
            .map(|(value, name, chosen)| Choice {
                label: t(name).into(),
                chosen,
                press: send(
                    cx,
                    "site-default",
                    vec![("kind", key.into()), ("value", value.into())],
                ),
            })
            .collect();
        let control = chips(
            tk,
            medium,
            SharedString::from(format!("site-default-{key}")),
            choices,
            false,
        );
        rows.push(row(
            tk,
            medium,
            t(label),
            None,
            vec![control.into_any_element()],
        ));
    }
    card(tk, rows).into_any_element()
}

/// A site with a choice of its own: the form that gives one, each such site, and forgetting them.
fn exceptions(snap: &PageSnapshot, look: &Look, cx: &Context<BrowserWindow>) -> AnyElement {
    let (tk, medium) = (look.tk, look.medium);
    let mut rows = vec![row(
        tk,
        medium,
        t("Site exception"),
        None,
        permission_controls(look, cx, "", None, None),
    )];
    for (index, origin) in snap.site.rules.keys().enumerate() {
        rows.push(link_row(
            tk,
            medium,
            ("site-exception", index),
            (origin.clone().into(), None),
            None,
            go(cx, site_address(origin)),
        ));
    }
    rows.push(button_row(
        look,
        "site-forget-all",
        (
            "Forget every site’s choices",
            Some(t("Reset site permission, cookie and zoom exceptions.").into()),
        ),
        "Forget all",
        open_sheet(cx, FORGET_ALL),
    ));
    group(
        tk,
        t("Add a site"),
        t("Choose a different permission for this website."),
        card(tk, rows),
    )
    .into_any_element()
}

/// The sites zoomed on their own: the form that zooms one, and each such site.
fn zoom(snap: &PageSnapshot, look: &Look, cx: &Context<BrowserWindow>) -> AnyElement {
    let (tk, medium) = (look.tk, look.medium);
    let mut rows = vec![row(
        tk,
        medium,
        t("Add a zoom exception"),
        None,
        zoom_controls(look, cx, "", None),
    )];
    for (index, (origin, zoom)) in snap.preferences.web.site_zoom.iter().enumerate() {
        let remove = button(
            tk,
            medium,
            ("site-zoom-remove", index),
            t("Remove"),
            set(cx, "site-zoom-remove", origin.clone()),
        );
        rows.push(row(
            tk,
            medium,
            origin.clone(),
            Some(format!("{zoom}%").into()),
            vec![remove.into_any_element()],
        ));
    }
    group(
        tk,
        t("Zoom"),
        t("Set the page zoom for a particular site."),
        card(tk, rows),
    )
    .into_any_element()
}

/// Every site of the profile: in its history or with settings of its own, narrowed as a search
/// is typed.
fn all_sites(snap: &PageSnapshot, look: &Look, cx: &Context<BrowserWindow>) -> AnyElement {
    let (tk, medium) = (look.tk, look.medium);
    let sites: BTreeSet<String> = snap
        .visited_addresses()
        .chain(snap.site.rules.keys().map(String::as_str))
        .chain(snap.site.cookie_exceptions.iter().map(String::as_str))
        .chain(snap.preferences.web.site_zoom.keys().map(String::as_str))
        .filter_map(site_origin)
        .collect();
    if sites.is_empty() {
        let none = row(
            tk,
            medium,
            t("No sites yet"),
            Some(t("Visited sites and site exceptions appear here.").into()),
            Vec::new(),
        );
        return group(tk, t("All sites"), "", card(tk, vec![none])).into_any_element();
    }
    let filter = SettingsForm {
        id: FILTER.into(),
        key: FILTER,
        fixed: Vec::new(),
        fields: vec![("q", SharedString::default())],
    };
    let typed = look
        .browser
        .settings_fields
        .field(FILTER, "q")
        .map(|field| field.read(cx).text().trim().to_lowercase())
        .unwrap_or_default();
    let mut rows = vec![row(
        tk,
        medium,
        t("Search sites"),
        None,
        vec![form_field(
            look,
            cx,
            &filter,
            ("q", t("Search sites"), px(220.)),
        )],
    )];
    for (index, origin) in sites
        .iter()
        .filter(|origin| typed.is_empty() || origin.to_lowercase().contains(&typed))
        .enumerate()
    {
        rows.push(link_row(
            tk,
            medium,
            ("all-sites", index),
            (origin.clone().into(), None),
            None,
            go(cx, site_address(origin)),
        ));
    }
    group(
        tk,
        t("All sites"),
        t("Sites in this profile’s browsing history or with their own settings."),
        card(tk, rows),
    )
    .into_any_element()
}

/// The sheet open over Site Settings, if one is: the question before every site's choices go,
/// or before one site's data or choices do.
pub(super) fn sheet(look: &Look, cx: &Context<BrowserWindow>) -> Option<AnyElement> {
    let open = look.browser.settings_sheet.clone()?;
    if open.as_ref() == FORGET_ALL {
        return Some(confirm_sheet(
            look,
            cx,
            ("site-forget-all", "confirm"),
            ("Forget all", "Remove all custom site choices?"),
        ));
    }
    content_site::sheet(&open, look, cx)
}
