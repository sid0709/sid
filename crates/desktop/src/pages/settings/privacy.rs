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
    let cookies = if snap.guest {
        group(
            "Third-party cookies",
            "",
            &row(
                "Block third-party cookies",
                "Chromium blocks third-party cookies in private windows.",
                "On",
            ),
        )
    } else {
        group(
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
        )
    };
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
                "Make it harder for people with access to your internet traffic to see which sites you visit. Sid uses a secure connection to look up a site’s IP address in the DNS (Domain Name System). For every profile, except a profile that uses a proxy, whose sites its proxy looks up.",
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
            lock_private(web.lock_private),
            identity(&web.user_agent, &web.time_zone),
            if snap.guest {
                String::new()
            } else {
                row(
                    "Delete data when Sid quits",
                    "Cookies and other site data, caches and the history of visits go each time Sid quits. Bookmarks, passwords, settings and open tabs stay.",
                    &switch(
                        "clear-on-exit",
                        "privacy",
                        "Delete data when Sid quits",
                        snap.preferences.clear_on_exit,
                    ),
                )
            },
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
        super::safety_check::page(snap),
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
    let detail = if cfg!(target_os = "macos") {
        "Asks macOS to leave Sid windows out of supported screenshots, recordings, and screen sharing. The menu bar and Dock still show. The agent still sees its pages."
    } else if cfg!(target_os = "windows") && !snap.guest {
        "Ask Windows to leave Sid windows out of supported screenshots, recordings, and screen sharing."
    } else {
        return String::new();
    };
    let detail = if snap.policy.policy.exclude_from_capture.is_some() {
        format!("{detail} Set by your organization.")
    } else {
        detail.to_string()
    };
    card(&row(
        title,
        &detail,
        &switch(
            "capture-exclusion",
            "privacy",
            title,
            snap.exclude_from_capture,
        ),
    ))
}

/// The lock of private windows, offered where Sid can check who is at the computer.
fn lock_private(enabled: bool) -> String {
    if !cfg!(target_os = "macos") {
        return String::new();
    }
    row(
        "Lock private windows",
        "When Sid is in the background, private windows hide their tabs and pages until Touch ID or your Mac password unlocks them.",
        &switch("lock-private", "privacy", "Lock private windows", enabled),
    )
}

/// The browser and time zone the profile's pages are told.
fn identity(agent: &str, zone: &str) -> String {
    let chosen = if agent.is_empty() {
        "default"
    } else {
        browser_core::USER_AGENTS
            .iter()
            .find(|(_, _, known)| *known == agent)
            .map_or("custom", |(key, _, _)| key)
    };
    let mut choices = vec![("default", "Sid (as it is)")];
    choices.extend(
        browser_core::USER_AGENTS
            .iter()
            .map(|(key, name, _)| (*key, *name)),
    );
    choices.push(("custom", "Custom"));
    let custom = form(
        "user-agent-custom",
        "privacy",
        &input("value", "Custom user agent", agent, "Mozilla/5.0 …"),
        "Use",
    );
    let time_zone = form(
        "time-zone",
        "privacy",
        &input(
            "value",
            "Time zone",
            zone,
            "Europe/Paris; empty for this computer's",
        ),
        "Use",
    );
    row(
        "Browser identity",
        "The browser this profile's pages are told they run in, in requests and to their scripts. Pages that open afterward see it.",
        &popup(
            "user-agent",
            "privacy",
            "Browser identity",
            &choices,
            chosen,
        ),
    ) + &row("Custom user agent", "", &custom)
        + &row(
            "Time zone pages see",
            "An IANA name such as America/New_York. Empty, this computer's.",
            &time_zone,
        )
}
