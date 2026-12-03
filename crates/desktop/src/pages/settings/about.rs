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
    let resources = [
        row_link(
            "Components",
            "The browser engine and other components.",
            "sid://components",
        ),
        row_link("Open-source notices", "", "sid://credits"),
    ]
    .concat();
    group("Version", "", &versions) + &group("Resources", "", &resources)
}
