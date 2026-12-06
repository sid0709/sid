use super::{PageSnapshot, controls::*};

const BACK: &str = "start-page";

pub(super) fn start_page(snap: &PageSnapshot) -> String {
    let colors = [
        ("0", "Solar"),
        ("1", "Lunar"),
        ("2", "Aurora"),
        ("3", "Nebula"),
    ];
    let prefs = &snap.preferences;
    let motions = browser_core::StartMotion::OPTIONS.map(|(_, key, title)| (key, title));
    let rows = [
        row(
            "Time",
            "The time, large, at the top right.",
            &switch("start-clock", BACK, "Time", snap.start_clock),
        ),
        row(
            "Date and greeting",
            "A greeting at the top left, and the date at the top right.",
            &switch(
                "start-greeting",
                BACK,
                "Date and greeting",
                snap.start_greeting,
            ),
        ),
        row(
            "Shortcuts",
            "The sites you go to most, and the ones you added.",
            &switch("start-shortcuts", BACK, "Shortcuts", snap.start_shortcuts),
        ),
        row(
            "Rows of shortcuts",
            "",
            &segment(
                "shortcut-rows",
                BACK,
                "Rows of shortcuts",
                &[("off", "One"), ("on", "Two")],
                on(prefs.two_shortcut_rows),
                !snap.start_shortcuts,
            ),
        ),
        row(
            "Ask the agent",
            "A button under the search box sends what you typed there to the agent, instead of searching.",
            &switch("start-agent", BACK, "Ask the agent", prefs.start_agent),
        ),
        row(
            "Reset shortcuts",
            "Remove shortcuts you added to the start page.",
            &confirm(
                "reset-shortcuts",
                "confirm",
                BACK,
                "Reset",
                "Remove the shortcuts you added?",
            ),
        ),
        row(
            "Colorway",
            "The color of Sid’s mark and of the page’s accents. Lunar is the icon’s own blue.",
            &popup(
                "start-color",
                BACK,
                "Colorway",
                &colors,
                &snap.start_color.to_string(),
            ),
        ),
        row(
            "Motion",
            "How the start page opens.",
            &popup(
                "start-motion",
                BACK,
                "Motion",
                &motions,
                prefs.start_motion.key(),
            ),
        ),
    ]
    .concat();
    card(&rows) + &new_tab(snap)
}

fn new_tab(snap: &PageSnapshot) -> String {
    let prefs = &snap.preferences;
    let mode = row(
        "New tab",
        "Open the search popup over the page, or open a new tab immediately.",
        &popup(
            "new-tab-mode",
            BACK,
            "New tab",
            &[("search", "Search popup"), ("start", "Start Page")],
            if prefs.new_tab_search {
                "search"
            } else {
                "start"
            },
        ),
    );
    let address = row(
        "New tab address",
        "Leave the address empty to open Sid’s Start Page.",
        &form(
            "new-tab-url",
            BACK,
            &input(
                "value",
                "New tab address",
                &prefs.new_tab_url,
                "https://example.com",
            ),
            "Save",
        ),
    );
    card(&(mode + &address))
}
