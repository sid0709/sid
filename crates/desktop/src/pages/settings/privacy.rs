use super::{PageSnapshot, controls::*, esc};

pub(super) fn privacy(snap: &PageSnapshot) -> String {
    let clear = clear_data(snap);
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
            row_link(
                "Site Settings",
                "Manage permissions and site exceptions.",
                "sid://settings/content",
            ),
            row_link("Browsing history", "", "sid://settings/history"),
        ]
        .concat(),
    );
    [super::shields::page(snap), capture(snap), clear, cookies, privacy].concat()
}

fn capture(snap: &PageSnapshot) -> String {
    let title = "Stealth mode";
    if cfg!(target_os = "windows") && !snap.guest {
        card(&row(
            title,
            "Ask Windows to leave Sid windows out of supported screenshots, recordings, and screen sharing.",
            &switch("capture-exclusion", "privacy", title, snap.exclude_from_capture),
        ))
    } else if cfg!(target_os = "macos") {
        card(&row(title, "macOS does not offer app-wide capture exclusion for browser windows.", ""))
    } else {
        String::new()
    }
}

fn clear_data(snap: &PageSnapshot) -> String {
    let history = format!("{} pages remembered by this profile.", snap.history.len());
    let mut fields = [
        ("history", "Browsing history", history.as_str(), true),
        (
            "downloads",
            "Download history",
            "Remove the list of downloads. Files stay on this computer.",
            true,
        ),
        (
            "cookies",
            "Cookies and other site data",
            "You may be signed out of websites.",
            false,
        ),
        (
            "cache",
            "Cached images and files",
            "Some pages may load more slowly on your next visit.",
            true,
        ),
    ]
    .map(|(key, title, detail, checked)| check(key, title, detail, checked))
    .concat();
    if !snap.guest {
        for (key, label, detail) in [
            (
                "saved-logins",
                "Saved passwords",
                "Remove passwords and usernames from this profile.",
            ),
            (
                "saved-cards",
                "Payment methods",
                "Remove cards saved for Autofill.",
            ),
            (
                "saved-addresses",
                "Addresses",
                "Remove addresses saved for Autofill.",
            ),
            (
                "site-permissions",
                "Site permissions",
                "Reset each site’s choices to the profile defaults.",
            ),
        ] {
            fields.push_str(&check(key, label, detail, false));
        }
    }
    let heading = row(
        "Clear browsing data",
        "",
        r#"<span class="detail">All time</span>"#,
    );
    let button = sheet(
        "Clear data…",
        "Clear browsing data?",
        "This removes the selected data from this profile.",
        &format!(
            r#"<div class="sheet-actions">{}<button class="button primary" type="submit" name="value" value="confirm">Clear data</button></div>"#,
            cancel_button(),
        ),
        None,
    );
    let action = esc(&action("clear-data", "privacy"));
    card(&format!(
        r#"<form action="{action}" method="post" data-clear-data><!--sid-form-token-->{heading}{fields}<div class="row row-end">{button}</div></form>"#,
    ))
}

fn check(key: &str, title: &str, detail: &str, checked: bool) -> String {
    let checked = if checked { " checked" } else { "" };
    format!(
        r#"<label class="row">{}<input type="checkbox" name="{key}"{checked}></label>"#,
        description(title, detail)
    )
}
