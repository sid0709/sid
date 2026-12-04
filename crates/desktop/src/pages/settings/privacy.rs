mod clear;

use super::{PageSnapshot, controls::*};

pub(super) fn privacy(snap: &PageSnapshot) -> String {
    let clear = clear::card_for(snap);
    let web = &snap.preferences.web;
    let exceptions: String = snap
        .site
        .cookie_exceptions
        .iter()
        .map(|origin| {
            row(
                origin,
                "",
                &submit("cookie-exception-remove", origin, "privacy", "Remove"),
            )
        })
        .collect();
    let cookies = group(
        "Third-party cookies",
        "",
        &[
            row(
                "Block third-party cookies",
                "Limit cookies from other sites on pages you visit.",
                &switch(
                    "third-party-cookies",
                    "privacy",
                    "Block third-party cookies",
                    web.block_third_party_cookies,
                ),
            ),
            row(
                "Sites allowed to use third-party cookies",
                "",
                &form(
                    "cookie-exception",
                    "privacy",
                    &input("value", "Site address", "", "example.com"),
                    "Add",
                ),
            ),
            exceptions,
        ]
        .concat(),
    );
    let dns = snap
        .secure_dns
        .filter(|_| !snap.guest)
        .map_or_else(String::new, |mode| {
            let options: Vec<_> = browser_core::SecureDns::OPTIONS
                .iter()
                .map(|(_, key, label)| (*key, *label))
                .collect();
            row(
                "Secure DNS",
                "Choose how Chromium resolves names across Sid.",
                &popup(
                    "secure-dns",
                    "privacy",
                    "Secure DNS provider",
                    &options,
                    mode.key(),
                ),
            )
        });
    let certificates = if snap.guest {
        String::new()
    } else {
        row(
            "Manage certificates",
            "Manage certificates and trust settings in Chromium.",
            &submit("manage-certificates", "open", "privacy", "Open"),
        )
    };
    let privacy = card(
        &[
            dns,
            row(
                "Always use HTTPS",
                "Upgrade top-level web requests to HTTPS. Localhost remains available for local development.",
                &switch("https-only", "privacy", "Always use HTTPS", web.https_only),
            ),
            row(
                "Send a “Do Not Track” request",
                "Websites decide how to respond to the request.",
                &switch("dnt", "privacy", "Do Not Track", web.do_not_track),
            ),
            certificates,
            row_link(
                "Site Settings",
                "Manage permissions and site exceptions.",
                "sid://settings/content",
            ),
            row(
                "New incognito window",
                "Open a private session that clears its browsing data when closed.",
                &submit("open-incognito", "open", "privacy", "Open"),
            ),
            row_link("Browsing history", "", "sid://settings/history"),
        ]
        .concat(),
    );
    [
        super::shields::page(snap),
        capture(snap),
        clear,
        cookies,
        privacy,
    ]
    .concat()
}

fn capture(snap: &PageSnapshot) -> String {
    let title = "Stealth mode";
    if cfg!(target_os = "windows") && !snap.guest {
        card(&row(
            title,
            "Ask Windows to leave Sid windows out of supported screenshots, recordings, and screen sharing.",
            &switch(
                "capture-exclusion",
                "privacy",
                title,
                snap.exclude_from_capture,
            ),
        ))
    } else if cfg!(target_os = "macos") {
        card(&row(
            title,
            "macOS does not offer app-wide capture exclusion for browser windows.",
            "",
        ))
    } else {
        String::new()
    }
}
