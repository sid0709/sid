use std::sync::OnceLock;

use base64::{Engine as _, engine::general_purpose::STANDARD};

use super::{CEF_VERSION, CHROMIUM_VERSION, SID_VERSION, controls::*, esc};

const LOGO: &[u8] = include_bytes!("../../../../../assets/icon/AppIcon-Dark-64.png");

pub(super) fn about_sid() -> String {
    static LOGO_DATA: OnceLock<String> = OnceLock::new();
    let logo = LOGO_DATA.get_or_init(|| STANDARD.encode(LOGO));
    let identity = format!(
        r#"<div class="about-identity"><img alt="" width="64" height="64" src="data:image/png;base64,{logo}"><div><h2>Sid Browser</h2><div>Sid will make you another sid</div><p>Version {}</p></div></div>"#,
        esc(SID_VERSION),
    );
    let updates = row(
        "Check for updates",
        "Check for the latest published Sid release.",
        &submit("check-updates", "check", "help", "Check"),
    );
    let versions = [
        ("Chromium", CHROMIUM_VERSION),
        ("Chromium Embedded Framework", CEF_VERSION),
    ]
    .map(|(label, version)| {
        row(
            label,
            "",
            &format!(
                r#"<span class="detail about-version">{}</span>"#,
                esc(version)
            ),
        )
    })
    .concat();
    let agent = r#"<div class="row"><div class="texts"><strong>User agent</strong><span class="detail" data-user-agent></span></div></div>"#;
    card(&(identity + &updates + &versions + agent))
        + &card(&row_link(
            "Open source licenses",
            "Sid is made possible by the Chromium open source project and other open source software.",
            "sid://settings/help/credits",
        ))
}
