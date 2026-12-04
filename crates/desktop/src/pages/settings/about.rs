use super::{CEF_VERSION, CHROMIUM_VERSION, SID_VERSION, controls::*};

pub(super) fn about_sid() -> String {
    let versions: String = [
        ("Sid", SID_VERSION),
        ("Chromium", CHROMIUM_VERSION),
        ("Chromium Embedded Framework", CEF_VERSION),
    ]
    .into_iter()
    .map(|(label, version)| row(label, version, ""))
    .collect();
    let updates = card(&row(
        "Check for updates",
        "Look for the latest published Sid release.",
        &submit("check-updates", "check", "help", "Check"),
    ));
    let resources = [
        row_link(
            "Components",
            "The browser engine and other components.",
            "sid://components",
        ),
        row_link("Open-source notices", "", "sid://credits"),
    ]
    .concat();
    group("Version", "", &versions) + &updates + &group("Resources", "", &resources)
}
