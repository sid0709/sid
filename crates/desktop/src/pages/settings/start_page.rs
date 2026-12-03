use super::{PageSnapshot, controls::*};

pub(super) fn start_page(snap: &PageSnapshot) -> String {
    let swatches: String = [(0, "Amber", "#fbaf58"), (1, "Blue", "#5685fb"), (2, "Mint", "#58fb9c"), (3, "Pink", "#fb58fb")]
        .into_iter().map(|(index, label, color)| format!(
            r#"<button class="swatch" style="--sample:{color}" type="submit" name="value" value="{index}" aria-pressed="{}" aria-label="{label}"></button>"#,
            index == snap.start_color,
        )).collect();
    let display = group(
        "Start page",
        "",
        &format!(
            "{}{}{}{}",
            row(
                "Color",
                "The mark on the start page.",
                &format!(
                    r#"<form class="swatches" method="post" action="{}"><!--sid-form-token-->{swatches}</form>"#,
                    action("start-color", "start-page"),
                )
            ),
            row(
                "Show the clock",
                "",
                &switch(
                    "start-clock",
                    "start-page",
                    "Show the clock",
                    snap.start_clock
                )
            ),
            row(
                "Show the date and greeting",
                "",
                &switch(
                    "start-greeting",
                    "start-page",
                    "Show the date and greeting",
                    snap.start_greeting
                )
            ),
            row(
                "Show shortcuts",
                "",
                &switch(
                    "start-shortcuts",
                    "start-page",
                    "Show shortcuts",
                    snap.start_shortcuts
                )
            ),
        ),
    );
    let shortcuts = card(
        &[
            row(
                "Rows of shortcuts",
                "",
                &segment(
                    "shortcut-rows",
                    "start-page",
                    "Rows of shortcuts",
                    &[("off", "One"), ("on", "Two")],
                    on(snap.preferences.two_shortcut_rows),
                    false,
                ),
            ),
            row(
                "Reset shortcuts",
                "Remove shortcuts added to the start page.",
                &confirm(
                    "reset-shortcuts",
                    "confirm",
                    "start-page",
                    "Reset",
                    "Remove the shortcuts you added?",
                ),
            ),
            row(
                "New tab address",
                "Leave this blank to open Sid’s start page.",
                &form(
                    "new-tab-url",
                    "start-page",
                    &input(
                        "value",
                        "New tab address",
                        &snap.preferences.new_tab_url,
                        "https://example.com",
                    ),
                    "Save",
                ),
            ),
        ]
        .concat(),
    );
    display + &shortcuts
}
