//! The safety check at the top of Settings > Privacy: a row for each setting and each kind of
//! stored data that matters for safety, whether it is as it should be, and a button that puts it
//! right or leads to where it is set. It is read from this profile's settings on the spot, so
//! there is nothing to wait for.

use browser_core::SitePermission;

use super::{PageSnapshot, controls::*, esc};
use crate::private_data::RecordKind;

/// A row that is fine shows a tick; one that is not shows `fix`, the button for it.
fn item(title: &'static str, detail: &'static str, good: bool, fix: &str) -> String {
    let control = if good {
        format!(
            r#"<span style="display:inline-flex;color:var(--sid-success)">{}</span>"#,
            icon("check-circle-fill", 20)
        )
    } else {
        fix.to_owned()
    };
    row(title, detail, &control)
}

/// A button that opens another part of Settings.
fn review(address: &str) -> String {
    format!(
        r#"<a class="button" href="{}">{}</a>"#,
        esc(address),
        esc(crate::locale::t("Review"))
    )
}

pub(super) fn page(snap: &PageSnapshot) -> String {
    if snap.guest {
        return String::new();
    }
    let web = &snap.preferences.web;
    let logins = snap
        .private_rows
        .iter()
        .filter(|record| record.kind == RecordKind::Login);
    let weak_sign_ins = logins.filter(|record| record.warning.is_some()).count();
    let powerful_sites = snap
        .site
        .rules
        .values()
        .filter(|rule| {
            rule.permissions.iter().any(|(permission, allowed)| {
                *allowed
                    && matches!(
                        permission,
                        SitePermission::Camera
                            | SitePermission::Microphone
                            | SitePermission::Location
                    )
            })
        })
        .count();
    let checks = vec![
        (
            "Ad and tracker blocking",
            "Ads and trackers are stopped before they load.",
            snap.shields.rules.enabled,
            submit("shields-enabled", "on", "privacy", "Turn on"),
        ),
        (
            "Third-party cookies",
            "Cookies from other sites are blocked, except on the sites you listed.",
            web.block_third_party_cookies,
            submit("third-party-cookies", "on", "privacy", "Turn on"),
        ),
        (
            "Secure connections",
            "Web addresses are upgraded to HTTPS.",
            web.https_only,
            submit("https-only", "on", "privacy", "Turn on"),
        ),
        (
            "Dangerous-site warning",
            "A page that phishing and malware lists name is not opened without a warning.",
            web.safe_browsing,
            submit("safe-browsing", "on", "privacy", "Turn on"),
        ),
        (
            "Update check",
            "Sid looks for a newer release once a day and tells you in About.",
            snap.preferences.auto_check_updates,
            submit("auto-check-updates", "on", "privacy", "Turn on"),
        ),
        (
            "Saved sign-ins",
            "No saved sign-in has a weak, reused or breached password.",
            weak_sign_ins == 0,
            review("sid://settings/sign-in"),
        ),
        (
            "Camera, microphone and location",
            "No site has been given your camera, microphone or location for good.",
            powerful_sites == 0,
            review("sid://settings/content"),
        ),
    ];
    let to_review = checks.iter().filter(|check| !check.2).count();
    let summary = if to_review == 0 {
        "Everything below is as it should be."
    } else {
        "Some of these need a look: they have a button."
    };
    let mut rows = row("Safety check", summary, "");
    for (title, detail, good, fix) in checks {
        rows.push_str(&item(title, detail, good, &fix));
    }
    card(&rows)
}
