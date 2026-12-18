//! Settings > Performance in GPUI: inactive tabs and sites kept active, Memory Saver, what happens
//! to tabs nobody looks at, the resource limits (`limits.rs`), Energy Saver and preloading. Its
//! rows, words and changes are the page's (`pages/settings/performance.rs`).

use browser_core::PerformancePreferences;
use engine_cef::EnergySaver;
use gpui::{AnyElement, Context, SharedString, prelude::*, px};

use super::{
    Look,
    forms::{icon_button, primary_button, sheet as sheet_over},
    limits::{self, HEAP_SHEET},
    parts::{button, card, link_row, row},
    wire::{
        chips_row, close_sheet, form_field, form_row, go, open_sheet, send_form, set, switch_row,
    },
};
use crate::{
    locale::t,
    pages::PageSnapshot,
    window::{BrowserWindow, SettingsForm},
};

/// The sheet that edits a site kept active is named for it: this, then the site.
const EDIT_SITE: &str = "edit-active-site:";

pub(super) fn render(
    snap: &PageSnapshot,
    look: &Look,
    cx: &Context<BrowserWindow>,
) -> Vec<AnyElement> {
    let prefs = &snap.preferences.performance;
    let (tk, medium) = (look.tk, look.medium);
    let site = SettingsForm {
        id: "keep-site-active".into(),
        key: "keep-site-active",
        fixed: Vec::new(),
        fields: vec![("value", SharedString::default())],
    };
    let mut details = vec![
        switch_row(
            look,
            cx,
            "inactive-ring",
            (
                "Inactive tabs appearance",
                Some(t("Show a dotted circle around the site icon when a tab is inactive.").into()),
            ),
            prefs.show_inactive_ring,
        ),
        link_row(
            tk,
            medium,
            "performance-preview-card",
            (
                t("Tab hover preview card appearance").into(),
                Some(t("Choose whether to show preview images and memory usage.").into()),
            ),
            None,
            go(
                cx,
                "sid://settings/appearance?find=tab%20hover%20preview%20card",
            ),
        ),
        form_row(
            look,
            cx,
            (
                "Always keep these sites active",
                Some(t("Sid keeps these sites active even when their tabs are hidden.").into()),
            ),
            &site,
            &[("value", "example.com", px(180.))],
            "Add",
        ),
    ];
    for (index, origin) in prefs.keep_active.iter().enumerate() {
        let edit = icon_button(
            tk,
            ("keep-active-edit", index),
            "pencil",
            open_sheet(cx, format!("{EDIT_SITE}{origin}")),
        );
        let remove = icon_button(
            tk,
            ("keep-active-remove", index),
            "trash",
            set(cx, "remove-active-site", origin.clone()),
        );
        details.push(row(
            tk,
            medium,
            origin.clone(),
            None,
            vec![edit.into_any_element(), remove.into_any_element()],
        ));
    }
    let mut cards = vec![
        card(tk, details).into_any_element(),
        memory_saver(prefs.pause_after_minutes, look, cx),
        lifecycle(prefs, look, cx),
        limits::card(snap, look, cx),
    ];
    if let Some(mode) = snap.energy_saver.filter(|_| !snap.guest) {
        cards.push(energy_saver(mode, look, cx));
    }
    cards.push(preload(snap, look, cx));
    cards
}

/// The sheet open over Performance, if one is: the cap on script memory, or a site kept active
/// being edited.
pub(super) fn sheet(
    snap: &PageSnapshot,
    look: &Look,
    cx: &Context<BrowserWindow>,
) -> Option<AnyElement> {
    let open = look.browser.settings_sheet.as_ref()?;
    if open.as_ref() == HEAP_SHEET {
        return Some(limits::heap_sheet(snap, look, cx));
    }
    let origin = open.strip_prefix(EDIT_SITE)?;
    let form = SettingsForm {
        id: open.clone(),
        key: "edit-active-site",
        fixed: vec![("original", origin.to_owned().into())],
        fields: vec![("value", origin.to_owned().into())],
    };
    let field = form_field(look, cx, &form, ("value", "example.com", px(384.)));
    let (tk, medium) = (look.tk, look.medium);
    let actions = vec![
        button(tk, medium, "sheet-cancel", t("Cancel"), close_sheet(cx)).into_any_element(),
        primary_button(tk, medium, "sheet-save", t("Save"), send_form(cx, &form))
            .into_any_element(),
    ];
    Some(
        sheet_over(
            tk,
            (t("Edit a site to keep active").into(), None),
            vec![field],
            actions,
        )
        .into_any_element(),
    )
}

fn memory_saver(minutes: u16, look: &Look, cx: &Context<BrowserWindow>) -> AnyElement {
    let enabled = minutes > 0;
    let mut rows = vec![switch_row(
        look,
        cx,
        "memory-saver",
        (
            "Memory Saver",
            Some(t("Sid pauses hidden tabs and asks Chromium to reclaim unused memory. Tabs resume when opened. Pinned tabs and pages playing media stay active.").into()),
        ),
        enabled,
    )];
    if enabled {
        let level = if minutes <= 15 {
            "5"
        } else if minutes <= 30 {
            "30"
        } else {
            "60"
        };
        rows.push(chips_row(
            look,
            cx,
            "pause-tabs",
            ("Memory Saver level", None),
            &[("60", "Moderate"), ("30", "Balanced"), ("5", "Maximum")],
            level,
            false,
        ));
    }
    card(look.tk, rows).into_any_element()
}

fn lifecycle(
    prefs: &PerformancePreferences,
    look: &Look,
    cx: &Context<BrowserWindow>,
) -> AnyElement {
    let rows = vec![
        chips_row(
            look,
            cx,
            "discard-tabs",
            (
                "Discard inactive tabs",
                Some(t("Sid frees the page of a tab that has been hidden for this long and loads it again when the tab is opened. Pinned tabs, playing media and kept-active sites stay loaded.").into()),
            ),
            &[
                ("0", "Never"),
                ("2", "2 hours"),
                ("4", "4 hours"),
                ("6", "6 hours"),
            ],
            &prefs.discard_after_hours.to_string(),
            false,
        ),
        chips_row(
            look,
            cx,
            "archive-tabs",
            (
                "Close inactive tabs",
                Some(t("Sid moves tabs that nobody has viewed for this long to the recently closed list, where they can be reopened.").into()),
            ),
            &[
                ("0", "Never"),
                ("1", "After 1 day"),
                ("7", "After 1 week"),
                ("30", "After 1 month"),
            ],
            &prefs.archive_after_days.to_string(),
            false,
        ),
    ];
    card(look.tk, rows).into_any_element()
}

fn energy_saver(mode: EnergySaver, look: &Look, cx: &Context<BrowserWindow>) -> AnyElement {
    let enabled = mode != EnergySaver::Off;
    let mut rows = vec![switch_row(
        look,
        cx,
        "energy-saver",
        (
            "Energy Saver",
            Some(t("Reduce background activity and visual effects to save power.").into()),
        ),
        enabled,
    )];
    if enabled {
        let (value, options): (_, &[(&str, &str)]) = match mode {
            EnergySaver::Always => (
                "always",
                &[
                    ("low", "20% or lower"),
                    ("unplugged", "Unplugged"),
                    ("always", "Always"),
                ],
            ),
            _ => (
                if mode == EnergySaver::Unplugged {
                    "unplugged"
                } else {
                    "low"
                },
                &[("low", "20% or lower"), ("unplugged", "Unplugged")],
            ),
        };
        rows.push(chips_row(
            look,
            cx,
            // The page's switch and its choice are sent as the same key.
            "energy-saver",
            ("Turn on Energy Saver", None),
            options,
            value,
            false,
        ));
    }
    card(look.tk, rows).into_any_element()
}

fn preload(snap: &PageSnapshot, look: &Look, cx: &Context<BrowserWindow>) -> AnyElement {
    let web = &snap.preferences.web;
    let mut rows = vec![switch_row(
        look,
        cx,
        "preload",
        (
            "Preload pages",
            Some(t("Sid preloads pages which makes browsing and searching faster. Each profile keeps its own choice; a profile that uses a proxy preloads nothing.").into()),
        ),
        web.preload_pages,
    )];
    if web.preload_pages {
        rows.push(chips_row(
            look,
            cx,
            "preload-level",
            (
                "Preloading level",
                Some(t("Extended preloading loads more pages and may use more data.").into()),
            ),
            &[("standard", "Standard"), ("extended", "Extended")],
            if web.extended_preload {
                "extended"
            } else {
                "standard"
            },
            false,
        ));
    }
    card(look.tk, rows).into_any_element()
}
