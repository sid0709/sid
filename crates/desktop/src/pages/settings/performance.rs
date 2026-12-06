use engine_cef::EnergySaver;

use super::{PageSnapshot, controls::*};

const BACK: &str = "performance";

pub(super) fn page(snap: &PageSnapshot) -> String {
    let prefs = &snap.preferences.performance;
    let details = [
        row(
            "Inactive tabs appearance",
            "Show a dotted circle around the site icon when a tab is inactive.",
            &switch(
                "inactive-ring",
                BACK,
                "Inactive tabs appearance",
                prefs.show_inactive_ring,
            ),
        ),
        row_link(
            "Tab hover preview card appearance",
            "Choose whether to show preview images and memory usage.",
            "sid://settings/appearance?find=tab%20hover%20preview%20card",
        ),
        row(
            "Always keep these sites active",
            "Sid keeps these sites active even when their tabs are hidden.",
            &form(
                "keep-site-active",
                BACK,
                &input("value", "Site", "", "example.com"),
                "Add",
            ),
        ),
    ]
    .concat();
    let sites: String = prefs
        .keep_active
        .iter()
        .map(|origin| exception(origin))
        .collect();
    let memory = memory_saver(prefs.pause_after_minutes);
    let lifecycle = tab_lifecycle(prefs);
    let preload = preload(snap);
    let energy = snap
        .energy_saver
        .filter(|_| !snap.guest)
        .map_or_else(String::new, energy_saver);
    card(&(details + &sites))
        + &memory
        + &lifecycle
        + &super::limits::page(snap)
        + &energy
        + &preload
}

fn tab_lifecycle(prefs: &browser_core::PerformancePreferences) -> String {
    let mut rows = row(
        "Discard inactive tabs",
        "Sid frees the page of a tab that has been hidden for this long and loads it again when the tab is opened. Pinned tabs, playing media and kept-active sites stay loaded.",
        &segment(
            "discard-tabs",
            BACK,
            "Discard inactive tabs",
            &[
                ("0", "Never"),
                ("2", "2 hours"),
                ("4", "4 hours"),
                ("6", "6 hours"),
            ],
            &prefs.discard_after_hours.to_string(),
            false,
        ),
    );
    rows.push_str(&row(
        "Close inactive tabs",
        "Sid moves tabs that nobody has viewed for this long to the recently closed list, where they can be reopened.",
        &segment(
            "archive-tabs",
            BACK,
            "Close inactive tabs",
            &[("0", "Never"), ("1", "After 1 day"), ("7", "After 1 week"), ("30", "After 1 month")],
            &prefs.archive_after_days.to_string(),
            false,
        ),
    ));
    card(&rows)
}

fn exception(origin: &str) -> String {
    let action = action("edit-active-site", BACK);
    let edit = format!(
        r#"<form method="post" action="{action}"><!--sid-form-token-->{}{}<div class="sheet-actions">{}<button class="button primary">{}</button></div></form>"#,
        hidden("original", origin),
        input("value", "Site address", origin, "example.com"),
        cancel_button(),
        super::esc(crate::locale::t("Save")),
    );
    row(
        data(origin),
        "",
        &format!(
            r#"<div class="form-controls">{}{}</div>"#,
            sheet(
                "Edit",
                "Edit a site to keep active",
                "",
                &edit,
                Some("pencil")
            ),
            icon_submit("remove-active-site", origin, BACK, "Remove", "trash", false),
        ),
    )
}

fn memory_saver(minutes: u16) -> String {
    let enabled = minutes > 0;
    let mut rows = row(
        "Memory Saver",
        "Sid pauses hidden tabs and asks Chromium to reclaim unused memory. Tabs resume when opened. Pinned tabs and pages playing media stay active.",
        &switch("memory-saver", BACK, "Memory Saver", enabled),
    );
    if enabled {
        rows.push_str(&row(
            "Memory Saver level",
            "",
            &segment(
                "pause-tabs",
                BACK,
                "Memory Saver level",
                &[("60", "Moderate"), ("30", "Balanced"), ("5", "Maximum")],
                if minutes <= 15 {
                    "5"
                } else if minutes <= 30 {
                    "30"
                } else {
                    "60"
                },
                false,
            ),
        ));
    }
    card(&rows)
}

fn energy_saver(mode: EnergySaver) -> String {
    let enabled = mode != EnergySaver::Off;
    let mut rows = row(
        "Energy Saver",
        "Reduce background activity and visual effects to save power.",
        &switch("energy-saver", BACK, "Energy Saver", enabled),
    );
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
        rows.push_str(&row(
            "Turn on Energy Saver",
            "",
            &segment(
                "energy-saver",
                BACK,
                "Turn on Energy Saver",
                options,
                value,
                false,
            ),
        ));
    }
    card(&rows)
}

fn preload(snap: &PageSnapshot) -> String {
    let web = &snap.preferences.web;
    let mut rows = row(
        "Preload pages",
        "Sid preloads pages which makes browsing and searching faster. Each profile keeps its own choice; a profile that uses a proxy preloads nothing.",
        &switch("preload", BACK, "Preload pages", web.preload_pages),
    );
    if web.preload_pages {
        rows.push_str(&row(
            "Preloading level",
            "Extended preloading loads more pages and may use more data.",
            &segment(
                "preload-level",
                BACK,
                "Preloading level",
                &[("standard", "Standard"), ("extended", "Extended")],
                if web.extended_preload {
                    "extended"
                } else {
                    "standard"
                },
                false,
            ),
        ));
    }
    card(&rows)
}
