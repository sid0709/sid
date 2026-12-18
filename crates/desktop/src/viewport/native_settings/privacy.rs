//! Settings > Privacy and Security in GPUI: the safety check and the blocker (`privacy/checks.rs`),
//! stealth mode, crash reports, email aliases and IP protection (`privacy/accounts.rs`), clearing
//! browsing data (`privacy/clear.rs`), third-party cookies, and the rest of privacy in one card:
//! secure DNS, HTTPS, dangerous sites, the private windows' lock, the browser's identity,
//! fingerprints, data deleted on quitting, Do Not Track and the ways to certificates, site
//! settings, an incognito window and the history. Its rows, words and changes are the page's
//! (`pages/settings/privacy.rs` and its parts).

mod accounts;
mod checks;
mod clear;
mod lists;

use browser_core::{FingerprintLevel, SecureDns, USER_AGENTS, user_agent_preset};
use design_ui::Value;
use engine_cef::threats::{WebRiskProblem, WebRiskStatus};
use gpui::{AnyElement, Context, SharedString, prelude::*, px};

use lists::safe_browsing_lists;

use super::{
    Look,
    parts::{button, card, group, link_row, plain, row},
    wire::{button_row, form_field, form_row, go, menu_for, named, send_form, set, switch_row},
};
use crate::{
    locale::t,
    pages::PageSnapshot,
    window::{BrowserWindow, SettingsForm},
};

pub(super) fn render(
    snap: &PageSnapshot,
    look: &Look,
    cx: &Context<BrowserWindow>,
) -> Vec<AnyElement> {
    let mut cards = Vec::new();
    cards.extend(checks::safety_check(snap, look, cx));
    cards.extend(checks::blocker(snap, look, cx));
    cards.extend(capture(snap, look, cx));
    cards.extend(accounts::crash_reports(snap, look, cx));
    cards.extend(accounts::aliases(snap, look, cx));
    cards.extend(accounts::ip_protection(snap, look, cx));
    cards.push(clear::card_for(snap, look, cx));
    cards.push(cookies(snap, look, cx));
    cards.push(privacy(snap, look, cx));
    cards
}

/// The sheet open over Privacy and Security, if one is.
pub(super) fn sheet(
    snap: &PageSnapshot,
    look: &Look,
    cx: &Context<BrowserWindow>,
) -> Option<AnyElement> {
    let open = look.browser.settings_sheet.clone()?;
    clear::sheet(&open, snap, look, cx)
        .or_else(|| checks::sheet(&open, look, cx))
        .or_else(|| accounts::sheet(&open, look, cx))
}

/// A form with one field, `value`, which holds `held`.
pub(super) fn one_field(id: &'static str, held: impl Into<SharedString>) -> SettingsForm {
    SettingsForm {
        id: id.into(),
        key: id,
        fixed: Vec::new(),
        fields: vec![("value", held.into())],
    }
}

/// Stealth mode: windows left out of screenshots and screen sharing, where the system allows it.
fn capture(snap: &PageSnapshot, look: &Look, cx: &Context<BrowserWindow>) -> Option<AnyElement> {
    let detail = if cfg!(target_os = "macos") {
        "Asks macOS to leave Sid windows out of supported screenshots, recordings, and screen sharing. The menu bar and Dock still show. The agent still sees its pages."
    } else if cfg!(target_os = "windows") && !snap.guest {
        "Ask Windows to leave Sid windows out of supported screenshots, recordings, and screen sharing."
    } else {
        return None;
    };
    let detail: SharedString = if snap.policy.policy.exclude_from_capture.is_some() {
        format!("{} {}", t(detail), t("Set by your organization.")).into()
    } else {
        t(detail).into()
    };
    let switch = switch_row(
        look,
        cx,
        "capture-exclusion",
        ("Stealth mode", Some(detail)),
        snap.exclude_from_capture,
    );
    Some(card(look.tk, vec![switch]).into_any_element())
}

/// Third-party cookies: blocked or not, and the sites allowed them.
fn cookies(snap: &PageSnapshot, look: &Look, cx: &Context<BrowserWindow>) -> AnyElement {
    let (tk, medium) = (look.tk, look.medium);
    let rows = if snap.guest {
        vec![row(
            tk,
            medium,
            t("Block third-party cookies"),
            Some(t("Chromium blocks third-party cookies in private windows.").into()),
            vec![Value::new(plain(tk), t("On")).into_any_element()],
        )]
    } else {
        let mut rows = vec![
            switch_row(
                look,
                cx,
                "third-party-cookies",
                (
                    "Block third-party cookies",
                    Some(t("Limit cookies from other sites on pages you visit.").into()),
                ),
                snap.preferences.web.block_third_party_cookies,
            ),
            form_row(
                look,
                cx,
                ("Sites allowed to use third-party cookies", None),
                &one_field("cookie-exception", ""),
                &[("value", "example.com", px(220.))],
                "Add",
            ),
        ];
        for (index, origin) in snap.site.cookie_exceptions.iter().enumerate() {
            let remove = button(
                tk,
                medium,
                ("cookie-exception-remove", index),
                t("Remove"),
                set(cx, "cookie-exception-remove", origin.clone()),
            );
            rows.push(row(
                tk,
                medium,
                origin.clone(),
                None,
                vec![remove.into_any_element()],
            ));
        }
        rows
    };
    group(tk, t("Third-party cookies"), "", card(tk, rows)).into_any_element()
}

/// The card of the rest of privacy, as the page draws it.
fn privacy(snap: &PageSnapshot, look: &Look, cx: &Context<BrowserWindow>) -> AnyElement {
    let (tk, medium) = (look.tk, look.medium);
    let web = &snap.preferences.web;
    let mut rows = Vec::new();
    if let Some(mode) = snap.secure_dns.filter(|_| !snap.guest) {
        let options: Vec<(&'static str, SharedString)> = SecureDns::OPTIONS
            .iter()
            .map(|(_, key, label)| (*key, t(label).into()))
            .collect();
        let menu = menu_for(
            look,
            cx,
            ("secure-dns".into(), "secure-dns"),
            Vec::new(),
            &options,
            mode.key(),
        );
        rows.push(row(
            tk,
            medium,
            t("Secure DNS"),
            Some(t("Make it harder for people with access to your internet traffic to see which sites you visit. Sid uses a secure connection to look up a site’s IP address in the DNS (Domain Name System). For every profile, except a profile that uses a proxy, whose sites its proxy looks up.").into()),
            vec![menu.into_any_element()],
        ));
    }
    rows.push(switch_row(
        look,
        cx,
        "https-only",
        (
            "Always use HTTPS",
            Some(t("Upgrade top-level web requests to HTTPS. Localhost remains available for local development.").into()),
        ),
        web.https_only,
    ));
    rows.extend(dangerous_sites(snap, look, cx));
    if cfg!(target_os = "macos") {
        rows.push(switch_row(
            look,
            cx,
            "lock-private",
            (
                "Lock private windows",
                Some(t("When Sid is in the background, private windows hide their tabs and pages until Touch ID or your Mac password unlocks them.").into()),
            ),
            web.lock_private,
        ));
    }
    rows.extend(identity(&web.user_agent, &web.time_zone, look, cx));
    if !snap.guest {
        rows.push(fingerprint(web.fingerprint, look, cx));
        rows.push(switch_row(
            look,
            cx,
            "clear-on-exit",
            (
                "Delete data when Sid quits",
                Some(t("Cookies and other site data, caches and the history of visits go each time Sid quits. Bookmarks, passwords, settings and open tabs stay.").into()),
            ),
            snap.preferences.clear_on_exit,
        ));
    }
    rows.push(switch_row(
        look,
        cx,
        "dnt",
        (
            "Send a “Do Not Track” request",
            Some(t("Websites decide how to respond to the request.").into()),
        ),
        web.do_not_track,
    ));
    if !snap.guest {
        rows.push(button_row(
            look,
            "manage-certificates",
            (
                "Manage certificates",
                Some(t("Manage certificates and trust settings in Chromium.").into()),
            ),
            "Open",
            set(cx, "manage-certificates", "open"),
        ));
    }
    rows.push(link_row(
        tk,
        medium,
        "privacy-site-settings",
        (
            t("Site Settings").into(),
            Some(t("Manage permissions and site exceptions.").into()),
        ),
        None,
        go(cx, "sid://settings/content"),
    ));
    rows.push(button_row(
        look,
        "open-incognito",
        (
            "New incognito window",
            Some(t("Open a private session that clears its browsing data when closed.").into()),
        ),
        "Open",
        set(cx, "open-incognito", "open"),
    ));
    rows.push(link_row(
        tk,
        medium,
        "privacy-history",
        (t("Browsing history").into(), None),
        None,
        go(cx, "sid://settings/history"),
    ));
    card(tk, rows).into_any_element()
}

/// The warning about dangerous sites, how its lists are, and Google Web Risk beside them.
/// Private and guest windows always warn.
fn dangerous_sites(
    snap: &PageSnapshot,
    look: &Look,
    cx: &Context<BrowserWindow>,
) -> Vec<AnyElement> {
    let (tk, medium) = (look.tk, look.medium);
    let title = "Warn about dangerous sites";
    let warning = if snap.guest {
        row(
            tk,
            medium,
            t(title),
            Some(t("Before a page on a public list of phishing and malware sites opens, Sid warns you. Private and guest windows always do.").into()),
            vec![Value::new(plain(tk), t("On")).into_any_element()],
        )
    } else {
        switch_row(
            look,
            cx,
            "safe-browsing",
            (
                title,
                Some(t("Sid checks the public lists on this device. Sid also checks Google Web Risk for this profile if you enable it below.").into()),
            ),
            snap.preferences.web.safe_browsing,
        )
    };
    let lists = row(
        tk,
        medium,
        t("Dangerous-site lists"),
        Some(safe_browsing_lists(&engine_cef::threats::status()).into()),
        Vec::new(),
    );
    let mut rows = vec![warning, lists];
    if snap.guest {
        return rows;
    }
    let status = snap
        .web_risk
        .as_ref()
        .map_or(WebRiskStatus::Off, |risk| risk.status());
    let form = SettingsForm {
        id: "web-risk-enable".into(),
        key: "web-risk-enable",
        fixed: Vec::new(),
        fields: vec![("web-risk-key", SharedString::default())],
    };
    let mut controls = vec![
        form_field(
            look,
            cx,
            &form,
            ("web-risk-key", t("Google Web Risk API key"), px(220.)),
        ),
        button(
            tk,
            medium,
            "web-risk-enable-send",
            t("Save key and enable"),
            send_form(cx, &form),
        )
        .into_any_element(),
    ];
    if snap.web_risk.as_ref().is_some_and(|risk| risk.has_key()) {
        controls.push(
            button(
                tk,
                medium,
                "web-risk-disable",
                t("Turn off and remove key"),
                set(cx, "web-risk-disable", "off"),
            )
            .into_any_element(),
        );
    }
    rows.push(row(
        tk,
        medium,
        t("Also use Google Web Risk"),
        Some(t("Sid sends only a matching hash prefix to Google. Your key is kept in this device’s credential store. Google can miss risky sites or flag safe ones. Requests use your Google Cloud project and may incur charges.").into()),
        controls,
    ));
    rows.push(row(
        tk,
        medium,
        t("Google Web Risk status"),
        Some(t(web_risk_said(status)).into()),
        Vec::new(),
    ));
    rows
}

/// What Google Web Risk's status says, as the page says it.
fn web_risk_said(status: WebRiskStatus) -> &'static str {
    use WebRiskProblem as Problem;
    match status {
        WebRiskStatus::Off => "Off",
        WebRiskStatus::Loading => "Opening the credential store…",
        WebRiskStatus::Updating => "Downloading Google Web Risk lists…",
        WebRiskStatus::Ready => "Google Web Risk lists are ready.",
        WebRiskStatus::Error(Problem::Keychain) => "Could not access the Google Web Risk key.",
        WebRiskStatus::Error(Problem::Credentials) => {
            "Google refused this key. Check the Web Risk API and key restrictions in Google Cloud."
        }
        WebRiskStatus::Error(Problem::Quota) => {
            "Google Web Risk request limit reached. Sid will try again later."
        }
        WebRiskStatus::Error(Problem::Network) => {
            "Could not reach Google Web Risk. Sid will try again later."
        }
        WebRiskStatus::Error(Problem::Response | Problem::Checksum) => {
            "Could not verify the Google Web Risk lists. Sid will try again later."
        }
        WebRiskStatus::Error(Problem::Storage) => {
            "Could not save the Google Web Risk lists on this device."
        }
    }
}

/// The browser and time zone the profile's pages are told.
fn identity(agent: &str, zone: &str, look: &Look, cx: &Context<BrowserWindow>) -> Vec<AnyElement> {
    let chosen = if agent.is_empty() {
        "default"
    } else {
        user_agent_preset(agent).unwrap_or("custom")
    };
    let mut choices: Vec<(&'static str, SharedString)> = named(&[("default", "Sid (as it is)")]);
    choices.extend(
        USER_AGENTS
            .iter()
            .map(|(key, name, _)| (*key, SharedString::from(*name))),
    );
    choices.push(("custom", t("Custom").into()));
    let menu = menu_for(
        look,
        cx,
        ("user-agent".into(), "user-agent"),
        Vec::new(),
        &choices,
        chosen,
    );
    vec![
        row(
            look.tk,
            look.medium,
            t("Browser identity"),
            Some(t("The browser this profile's pages are told they run in, in requests and to their scripts. Pages that open afterward see it.").into()),
            vec![menu.into_any_element()],
        ),
        form_row(
            look,
            cx,
            ("Custom user agent", None),
            &one_field("user-agent-custom", agent.to_owned()),
            &[("value", "Mozilla/5.0 …", px(260.))],
            "Use",
        ),
        form_row(
            look,
            cx,
            (
                "Time zone pages see",
                Some(t("An IANA name such as America/New_York. Empty, this computer's.").into()),
            ),
            &one_field("time-zone", zone.to_owned()),
            &[("value", t("Europe/Paris; empty for this computer's"), px(260.))],
            "Use",
        ),
    ]
}

/// Fingerprint protection, where Sid's own engine can give it.
fn fingerprint(level: FingerprintLevel, look: &Look, cx: &Context<BrowserWindow>) -> AnyElement {
    let title = t("Fingerprint protection");
    if !engine_cef::sid_engine::supports(engine_cef::sid_engine::FINGERPRINT) {
        return row(
            look.tk,
            look.medium,
            title,
            Some(t("Needs Sid's own engine build. This build of Sid is not one.").into()),
            Vec::new(),
        );
    }
    let options: Vec<(&'static str, SharedString)> = FingerprintLevel::OPTIONS
        .iter()
        .map(|(_, key, label)| (*key, t(label).into()))
        .collect();
    let menu = menu_for(
        look,
        cx,
        ("fingerprint".into(), "fingerprint"),
        Vec::new(),
        &options,
        level.key(),
    );
    row(
        look.tk,
        look.medium,
        title,
        Some(t("Adds noise to the canvas, WebGL and audio readings that pages use to recognize this computer, and reports at most 8 processor cores. Strong also limits fonts, adds the usual Chrome speech voices, and reports 4 cores and a common screen size. It does not hide your IP address, is not as strong as Tor Browser, and cannot stop every kind of fingerprinting. Pages that open afterward are covered; restart Sid to be sure.").into()),
        vec![menu.into_any_element()],
    )
}
