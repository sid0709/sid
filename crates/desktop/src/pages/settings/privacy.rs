mod aliases;
mod clear;
mod crash_reports;
mod ip_protection;
mod web_risk;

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
                &super::esc(crate::locale::t("On")),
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
            safe_browsing(snap),
            lock_private(web.lock_private),
            identity(&web.user_agent, &web.time_zone),
            super::fingerprint::fingerprint(snap),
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
        crash_reports::page(snap),
        aliases::page(snap),
        ip_protection::page(snap),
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
        join(&[detail, "Set by your organization."])
    } else {
        Text::Words(detail)
    };
    card(&row(
        title,
        detail,
        &switch(
            "capture-exclusion",
            "privacy",
            title,
            snap.exclude_from_capture,
        ),
    ))
}

/// The warning about phishing and malware sites, and how its lists are. Private and guest
/// windows always warn.
fn safe_browsing(snap: &PageSnapshot) -> String {
    let title = "Warn about dangerous sites";
    let control = if snap.guest {
        "On".to_owned()
    } else {
        switch(
            "safe-browsing",
            "privacy",
            title,
            snap.preferences.web.safe_browsing,
        )
    };
    let detail = if snap.guest {
        "Before a page on a public list of phishing and malware sites opens, Sid warns you. Private and guest windows always do."
    } else {
        "Sid checks the public lists on this device. Sid also checks Google Web Risk for this profile if you enable it below."
    };
    row(title, detail, &control)
        + &row(
            "Dangerous-site lists",
            safe_browsing_lists(&engine_cef::threats::status()),
            "",
        )
        + &web_risk::card(snap)
}

/// How the lists are: where they come from, how many addresses, when they were checked.
pub(crate) fn safe_browsing_lists(status: &engine_cef::threats::Status) -> String {
    use crate::locale::{is_korean, phrase};

    // The feeds' names, joined the way the language joins two.
    let sources = engine_cef::threats::sources().join(if is_korean() { " 및 " } else { " and " });
    let mut detail = if status.ready {
        phrase(
            "{0} addresses from {1}, checked once a day.",
            &[&grouped(status.entries), &sources],
        )
    } else if status.updating {
        phrase("Downloading {}…", &[&sources])
    } else {
        phrase(
            "{} are downloaded when Sid can; until then no page is warned about.",
            &[&sources],
        )
    };
    if let Some(updated) = status.updated {
        detail.push(' ');
        detail.push_str(&phrase(
            "Last checked {}.",
            &[&crate::relative::ago(updated)],
        ));
    }
    for problem in &status.problems {
        detail.push(' ');
        detail.push_str(&feed_problem(problem));
    }
    detail
}

fn feed_problem(problem: &engine_cef::threats::FeedProblem) -> String {
    use crate::locale::{phrase, t};
    use engine_cef::threats::FeedError;

    let reason = match problem.kind {
        FeedError::Unreachable => t("not reachable").into(),
        FeedError::Http(code) => phrase("HTTP error {}", &[&code]),
        FeedError::Incomplete => t("too big or cut short").into(),
        FeedError::TooShort => t("too short to be a feed").into(),
        FeedError::NoAddresses => t("no addresses in it").into(),
        FeedError::CouldNotSave => t("could not save the new copy").into(),
    };
    phrase(
        if problem.has_cached_copy {
            "Could not update {} ({}). The last copy is used."
        } else {
            "Could not update {} ({}). This list is unavailable."
        },
        &[&problem.name, &reason],
    )
}

/// A number with a comma between its thousands.
fn grouped(number: usize) -> String {
    let digits = number.to_string();
    let mut out = String::with_capacity(digits.len() + digits.len() / 3);
    for (index, digit) in digits.chars().enumerate() {
        if index > 0 && (digits.len() - index).is_multiple_of(3) {
            out.push(',');
        }
        out.push(digit);
    }
    out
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
        browser_core::user_agent_preset(agent).unwrap_or("custom")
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

#[cfg(test)]
mod tests {
    use engine_cef::threats::{FeedError, FeedProblem, Status};

    use super::{grouped, safe_browsing, safe_browsing_lists};
    use crate::pages::snapshot::snapshot;

    #[test]
    fn numbers_have_commas_between_thousands() {
        assert_eq!(grouped(0), "0");
        assert_eq!(grouped(999), "999");
        assert_eq!(grouped(1_000), "1,000");
        assert_eq!(grouped(48_213), "48,213");
        assert_eq!(grouped(1_234_567), "1,234,567");
    }

    #[test]
    fn the_lists_are_described_by_what_they_hold_and_what_went_wrong() {
        let none = Status::default();
        assert!(safe_browsing_lists(&none).contains("no page is warned about"));
        let loading = Status {
            updating: true,
            ..Status::default()
        };
        assert!(safe_browsing_lists(&loading).starts_with("Downloading URLhaus and OpenPhish"));
        let ready = Status {
            ready: true,
            entries: 12_345,
            updated: Some(std::time::SystemTime::now()),
            problems: vec![FeedProblem {
                name: "OpenPhish",
                kind: FeedError::Http(403),
                has_cached_copy: true,
            }],
            ..Status::default()
        };
        let text = safe_browsing_lists(&ready);
        assert!(
            text.starts_with("12,345 addresses from URLhaus and OpenPhish"),
            "{text}"
        );
        assert!(text.contains("Last checked now."), "{text}");
        assert!(
            text.ends_with("OpenPhish (HTTP error 403). The last copy is used."),
            "{text}"
        );
        let (text, missing) =
            crate::locale::testing::drawn_in(true, || safe_browsing_lists(&ready));
        assert!(missing.is_empty(), "{missing:?}");
        assert!(
            text.contains("OpenPhish 목록을 업데이트할 수 없습니다(HTTP 오류 403)"),
            "{text}"
        );
    }

    #[test]
    fn the_warning_has_a_switch_in_a_window_and_none_in_a_private_one() {
        let profile = browser_core::Profile::default();
        let window = safe_browsing(&snapshot(&profile, false, "", "", false, true));
        assert!(window.contains("Warn about dangerous sites"));
        assert!(window.contains("sid://settings/apply/safe-browsing?back=privacy"));
        assert!(window.contains("sid://settings/apply/web-risk-enable?back=privacy"));
        assert!(window.contains(r#"name="web-risk-key" type="password""#));
        assert!(window.contains(r#"role="switch""#));
        assert!(
            window.contains(r#"aria-checked="true""#),
            "on from the start"
        );
        let private = safe_browsing(&snapshot(&profile, false, "", "", true, true));
        assert!(private.contains("Warn about dangerous sites"));
        assert!(!private.contains("safe-browsing"));
        assert!(!private.contains("web-risk-enable"));
        assert!(private.contains("always do"));
    }
}
