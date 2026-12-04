use super::{PageSnapshot, controls::*};

pub(super) fn pause(snap: &PageSnapshot) -> String {
    let prefs = &snap.preferences.performance;
    let delay = [
        ("0", "Off"),
        ("5", "5 minutes"),
        ("15", "15 minutes"),
        ("30", "30 minutes"),
        ("60", "1 hour"),
    ];
    let pause = row(
        "Pause inactive tabs",
        "Pause hidden pages after a delay. Pinned tabs and pages playing media stay active.",
        &form(
            "pause-tabs",
            "performance",
            &select(
                "value",
                "Pause delay",
                &delay,
                &prefs.pause_after_minutes.to_string(),
            ),
            "Save",
        ),
    );
    let add = row(
        "Always keep these sites active",
        "",
        &form(
            "keep-site-active",
            "performance",
            &input("value", "Site", "", "example.com"),
            "Add",
        ),
    );
    let sites: String = prefs
        .keep_active
        .iter()
        .map(|origin| {
            row(
                origin,
                "",
                &submit("remove-active-site", origin, "performance", "Remove"),
            )
        })
        .collect();
    group("Inactive tabs", "", &(pause + &add + &sites))
}
