//! The pages that say what is so, with nothing to change: this build and its profile, the
//! preferences, the policy, the notices of the software Sid is made of, a site an organization
//! blocked, a frame Chromium makes, a Chromium address Sid has no page for, and an address of
//! Settings that is none of these. Their rows and words are those of the pages they replace
//! (`pages/settings/diagnostics.rs`).

use std::env::consts::{ARCH, OS};

use browser_core::{BuiltinGroup, builtin_pages};
use gpui::{AnyElement, Context, SharedString, prelude::*};

use super::super::{
    Look,
    parts::{card, link_row, row},
    wire::{button_row, go, set},
};
use crate::{
    locale::{phrase, t},
    pages::{CEF_VERSION, CHROMIUM_VERSION, PageSnapshot, SID_VERSION},
    window::BrowserWindow,
};

/// What a row says: its name, and what is said under it.
type Said = (String, Option<String>);

/// A card of rows, each a name and what it is.
fn said(look: &Look, rows: Vec<Said>) -> Vec<AnyElement> {
    let (tk, medium) = (look.tk, look.medium);
    let rows = rows
        .into_iter()
        .map(|(name, value)| row(tk, medium, name, value.map(SharedString::from), Vec::new()))
        .collect();
    vec![card(tk, rows).into_any_element()]
}

fn plain(name: &str, value: impl Into<String>) -> Said {
    (name.to_owned(), Some(value.into()))
}

/// This build of Sid and its engine, the system and the profile it runs in.
pub(super) fn information(snap: &PageSnapshot, look: &Look) -> Vec<AnyElement> {
    said(look, information_rows(snap))
}

fn information_rows(snap: &PageSnapshot) -> Vec<Said> {
    let debugging = match browser_core::remote_debugging_port() {
        None => t("Off. Start Sid with SID_REMOTE_DEBUGGING_PORT to turn it on.").to_owned(),
        Some(0) => t("On with an automatically selected loopback port.").to_owned(),
        Some(port) => phrase(
            "On at 127.0.0.1:{}: programs on this computer can drive Sid",
            &[&port],
        ),
    };
    vec![
        plain(t("Sid"), SID_VERSION),
        plain(t("Chromium"), CHROMIUM_VERSION),
        plain(t("Chromium Embedded Framework"), CEF_VERSION),
        plain(t("System"), format!("{OS} {ARCH}")),
        plain(t("Profile"), snap.profile_name.clone()),
        plain(t("Profile files"), snap.profile_path.clone()),
        plain(
            t("Windowless rendering"),
            t(if cfg!(target_os = "linux") {
                "On"
            } else {
                "Off"
            }),
        ),
        plain(t("Remote debugging"), debugging),
    ]
}

/// The preferences of the profile, as they stand.
pub(super) fn preferences(snap: &PageSnapshot, look: &Look) -> Vec<AnyElement> {
    said(
        look,
        vec![
            plain(
                t("Appearance"),
                t(if snap.is_light() { "Light" } else { "Dark" }),
            ),
            plain(t("Search engine"), snap.search_engine.name()),
            plain(
                t("Restore session"),
                t(if snap.restore_session { "On" } else { "Off" }),
            ),
            plain(t("Site exceptions"), snap.site.rules.len().to_string()),
        ],
    )
}

/// The policies of an organization that apply to the browser, and where Sid reads them.
pub(super) fn policy(snap: &PageSnapshot, look: &Look) -> Vec<AnyElement> {
    said(look, policy_rows(snap))
}

fn policy_rows(snap: &PageSnapshot) -> Vec<Said> {
    let entries = snap.policy.policy.entries();
    let mut rows: Vec<Said> = entries
        .iter()
        .map(|(name, value)| plain(name, value.to_string()))
        .collect();
    if entries.is_empty() {
        rows.push((t("No policies are set").to_owned(), None));
    }
    rows.push(plain(
        t("Where Sid reads its policy"),
        snap.policy.note.clone(),
    ));
    rows
}

/// A site an organization blocked, and the way to the policy that did.
pub(super) fn blocked(look: &Look, cx: &Context<BrowserWindow>) -> Vec<AnyElement> {
    let (tk, medium) = (look.tk, look.medium);
    vec![
        card(
            tk,
            vec![
                row(
                    tk,
                    medium,
                    t("Your organization blocked this site"),
                    Some(blocked_site(look.address).into()),
                    Vec::new(),
                ),
                link_row(
                    tk,
                    medium,
                    "blocked-policy",
                    (
                        t("Policy").into(),
                        Some(t("The policies your organization set for Sid.").into()),
                    ),
                    None,
                    go(cx, "sid://settings/system/policy"),
                ),
            ],
        )
        .into_any_element(),
    ]
}

/// The site a tab shows the page for: the host of the address it was asked for.
fn blocked_site(page: &str) -> String {
    let address = match browser_core::route(page) {
        Some(browser_core::Route::Page(url)) => url::form_urlencoded::parse(url.query.as_bytes())
            .find(|(key, _)| key == "address")
            .map(|(_, value)| value.into_owned())
            .unwrap_or_default(),
        _ => String::new(),
    };
    url::Url::parse(&address)
        .ok()
        .and_then(|url| url.host_str().map(str::to_owned))
        .unwrap_or(address)
}

/// A frame Chromium makes of its own, by name.
pub(super) fn embedded(name: &str, look: &Look) -> Vec<AnyElement> {
    said(look, vec![plain(t("Chromium interface frame"), name)])
}

/// A Chromium address Sid has no page for: what it would be, and where to look instead.
pub(super) fn chromium(host: &str, look: &Look, cx: &Context<BrowserWindow>) -> Vec<AnyElement> {
    let (tk, medium) = (look.tk, look.medium);
    let Some(page) = builtin_pages().iter().find(|page| page.host == host) else {
        return Vec::new();
    };
    let rows = match page.group {
        BuiltinGroup::Command => vec![row(
            tk,
            medium,
            t(page.summary),
            Some(t("The address is listed for reference.").into()),
            Vec::new(),
        )],
        BuiltinGroup::Removed => vec![row(tk, medium, t(page.summary), None, Vec::new())],
        // Sid knows the address so that a Chrome link lands somewhere, but has no page for it: it
        // says so, and points to what it does have.
        _ => vec![
            row(
                tk,
                medium,
                t(page.summary),
                Some(
                    t("Sid has no page for this Chromium address: it shows internals Sid does not expose.")
                        .into(),
                ),
                Vec::new(),
            ),
            link_row(
                tk,
                medium,
                "chromium-information",
                (
                    t("System information").into(),
                    Some(t("This build of Sid, its engine and its profile.").into()),
                ),
                None,
                go(cx, "sid://settings/system/information"),
            ),
        ],
    };
    vec![card(tk, rows).into_any_element()]
}

/// The notices of the software Sid is made of, and the way to the files that ship with it.
pub(super) fn credits(look: &Look, cx: &Context<BrowserWindow>) -> Vec<AnyElement> {
    let (tk, medium) = (look.tk, look.medium);
    let mut rows: Vec<AnyElement> = credit_rows()
        .into_iter()
        .map(|(name, line)| row(tk, medium, name, Some(line.into()), Vec::new()))
        .collect();
    rows.push(button_row(
        look,
        "reveal-licenses",
        (
            "License files",
            Some(t("The notices that ship with Sid, in its folder.").into()),
        ),
        "Show",
        set(cx, "reveal-licenses", "open"),
    ));
    vec![card(tk, rows).into_any_element()]
}

fn credit_rows() -> [(&'static str, &'static str); 5] {
    [
        (
            t("Sid"),
            t(
                "This browser. All rights reserved; the notice is in the LICENSE file that ships with Sid.",
            ),
        ),
        (
            t("Chromium"),
            t(
                "The browser engine. BSD-3-Clause, with the licenses of its own components in CREDITS.html.",
            ),
        ),
        (
            t("Chromium Embedded Framework"),
            t("Hosts Chromium inside Sid. BSD-3-Clause, in LICENSE.txt."),
        ),
        (t("GPUI"), t("Draws Sid’s native interface. Apache-2.0.")),
        (
            t("Rust crates"),
            t("Each under its own license, as Cargo.lock lists them."),
        ),
    ]
}

/// An address of Settings that leads nowhere: the way back to Settings.
pub(super) fn unavailable(look: &Look, cx: &Context<BrowserWindow>) -> Vec<AnyElement> {
    let (tk, medium) = (look.tk, look.medium);
    vec![
        card(
            tk,
            vec![link_row(
                tk,
                medium,
                "unavailable-settings",
                (t("Open Settings").into(), None),
                None,
                go(cx, "sid://settings"),
            )],
        )
        .into_any_element(),
    ]
}

#[cfg(test)]
mod tests {
    use browser_core::Profile;

    use super::*;

    fn snap() -> PageSnapshot {
        crate::pages::snapshot_for_tests(&Profile::default())
    }

    #[test]
    fn this_build_says_what_it_is_in_the_order_the_page_did() {
        let mut snap = snap();
        snap.profile_name = "Work".into();
        snap.profile_path = "/Users/me/Sid/work".into();
        let rows = information_rows(&snap);
        let names: Vec<&str> = rows.iter().map(|row| row.0.as_str()).collect();
        assert_eq!(
            names,
            [
                "Sid",
                "Chromium",
                "Chromium Embedded Framework",
                "System",
                "Profile",
                "Profile files",
                "Windowless rendering",
                "Remote debugging"
            ]
        );
        let values: Vec<String> = rows.into_iter().filter_map(|row| row.1).collect();
        assert_eq!(values[0], SID_VERSION);
        assert_eq!(values[4], "Work");
        assert_eq!(values[5], "/Users/me/Sid/work");
        assert!(values[3].contains(OS));
    }

    #[test]
    fn a_profile_with_no_policy_says_so_and_where_policy_is_read() {
        let rows = policy_rows(&snap());
        assert_eq!(rows[0], ("No policies are set".to_owned(), None));
        assert_eq!(rows.last().unwrap().0, "Where Sid reads its policy");
    }

    #[test]
    fn the_site_a_tab_was_blocked_from_is_its_host() {
        assert_eq!(
            blocked_site(
                "sid://settings/system/blocked?address=https%3A%2F%2Fwww.example.com%2Fa%3Fb"
            ),
            "www.example.com"
        );
        // What is no address is said as it is.
        assert_eq!(
            blocked_site("sid://settings/system/blocked?address=not+an+address"),
            "not an address"
        );
        assert_eq!(blocked_site("sid://settings/system/blocked"), "");
    }

    #[test]
    fn the_licence_row_does_not_claim_a_license_the_repository_does_not_have() {
        let notices: String = credit_rows()
            .iter()
            .map(|(name, line)| format!("{name} {line}"))
            .collect();
        assert!(!notices.contains("MIT or Apache"), "{notices}");
        assert!(notices.contains("All rights reserved"));
    }

    #[test]
    fn what_these_pages_say_is_told_in_korean() {
        let (_, missing) = crate::locale::testing::drawn_in(true, || {
            let mut said: Vec<String> = information_rows(&snap())
                .into_iter()
                .chain(policy_rows(&snap()))
                .map(|row| row.0)
                .collect();
            said.extend(
                credit_rows()
                    .iter()
                    .flat_map(|(name, line)| [name.to_string(), line.to_string()]),
            );
            said
        });
        assert!(missing.is_empty(), "no Korean for {missing:?}");
    }
}
