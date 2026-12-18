//! Settings > Start Page and Tabs in GPUI: what the start page shows, its shortcuts (reset behind
//! a question), its colours and motion, and what a new tab opens. Its rows, words and changes are
//! the page's (`pages/settings/start_page.rs`).

use browser_core::StartMotion;
use gpui::{AnyElement, Context, prelude::*, px};

use super::{
    Look,
    parts::{card, row},
    wire::{
        button_row, chips_row, confirm_sheet, form_row, menu_for, named, open_sheet, switch_row,
    },
};
use crate::{
    locale::t,
    pages::PageSnapshot,
    window::{BrowserWindow, SettingsForm},
};

/// The sheet that asks before the shortcuts a person added go.
const RESET: &str = "reset-shortcuts";

pub(super) fn render(
    snap: &PageSnapshot,
    look: &Look,
    cx: &Context<BrowserWindow>,
) -> Vec<AnyElement> {
    let prefs = &snap.preferences;
    let (tk, medium) = (look.tk, look.medium);
    let colors = [
        ("0", "Solar"),
        ("1", "Lunar"),
        ("2", "Aurora"),
        ("3", "Nebula"),
    ];
    let motions: Vec<(&'static str, &'static str)> = StartMotion::OPTIONS
        .iter()
        .map(|(_, key, title)| (*key, *title))
        .collect();
    let rows = vec![
        switch_row(
            look,
            cx,
            "start-clock",
            ("Time", Some(t("The time, large, at the top right.").into())),
            snap.start_clock,
        ),
        switch_row(
            look,
            cx,
            "start-greeting",
            (
                "Date and greeting",
                Some(t("A greeting at the top left, and the date at the top right.").into()),
            ),
            snap.start_greeting,
        ),
        switch_row(
            look,
            cx,
            "start-shortcuts",
            (
                "Shortcuts",
                Some(t("The sites you go to most, and the ones you added.").into()),
            ),
            snap.start_shortcuts,
        ),
        chips_row(
            look,
            cx,
            "shortcut-rows",
            ("Rows of shortcuts", None),
            &[("off", "One"), ("on", "Two")],
            if prefs.two_shortcut_rows { "on" } else { "off" },
            !snap.start_shortcuts,
        ),
        switch_row(
            look,
            cx,
            "start-agent",
            (
                "Ask the agent",
                Some(t("A button under the search box sends what you typed there to the agent, instead of searching.").into()),
            ),
            prefs.start_agent,
        ),
        button_row(
            look,
            "reset-shortcuts",
            (
                "Reset shortcuts",
                Some(t("Remove shortcuts you added to the start page.").into()),
            ),
            "Reset",
            open_sheet(cx, RESET),
        ),
        row(
            tk,
            medium,
            t("Colorway"),
            Some(t("The color of Sid’s mark and of the page’s accents. Lunar is the icon’s own blue.").into()),
            vec![
                menu_for(
                    look,
                    cx,
                    ("start-color".into(), "start-color"),
                    Vec::new(),
                    &named(&colors),
                    &snap.start_color.to_string(),
                )
                .into_any_element(),
            ],
        ),
        row(
            tk,
            medium,
            t("Motion"),
            Some(t("How the start page opens.").into()),
            vec![
                menu_for(
                    look,
                    cx,
                    ("start-motion".into(), "start-motion"),
                    Vec::new(),
                    &named(&motions),
                    prefs.start_motion.key(),
                )
                .into_any_element(),
            ],
        ),
    ];
    let mode = row(
        tk,
        medium,
        t("New tab"),
        Some(t("Open the search popup over the page, or open a new tab immediately.").into()),
        vec![
            menu_for(
                look,
                cx,
                ("new-tab-mode".into(), "new-tab-mode"),
                Vec::new(),
                &named(&[("search", "Search popup"), ("start", "Start Page")]),
                if prefs.new_tab_search {
                    "search"
                } else {
                    "start"
                },
            )
            .into_any_element(),
        ],
    );
    let address = SettingsForm {
        id: "new-tab-url".into(),
        key: "new-tab-url",
        fixed: Vec::new(),
        fields: vec![("value", prefs.new_tab_url.clone().into())],
    };
    let address = form_row(
        look,
        cx,
        (
            "New tab address",
            Some(t("Leave the address empty to open Sid’s Start Page.").into()),
        ),
        &address,
        &[("value", "https://example.com", px(220.))],
        "Save",
    );
    vec![
        card(tk, rows).into_any_element(),
        card(tk, vec![mode, address]).into_any_element(),
    ]
}

/// The question before the added shortcuts go, when it is open.
pub(super) fn sheet(look: &Look, cx: &Context<BrowserWindow>) -> Option<AnyElement> {
    let open = look.browser.settings_sheet.as_ref()?;
    (open.as_ref() == RESET).then(|| {
        confirm_sheet(
            look,
            cx,
            ("reset-shortcuts", "confirm"),
            ("Reset", "Remove the shortcuts you added?"),
        )
    })
}
