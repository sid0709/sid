//! Privacy and Security's safety check, and the blocker of ads and trackers with its lists, the
//! sites it spares and its report by day, as the page draws them (`pages/settings/safety_check.rs`,
//! `pages/settings/shields.rs`).

use std::{collections::HashMap, time::SystemTime};

use browser_core::SitePermission;
use design_tokens::{control, row as spacing};
use design_ui::{Bars, Value, icon};
use gpui::{AnyElement, Context, SharedString, div, prelude::*};

use super::super::{
    Look,
    parts::{button, card, plain, row},
    wire::{confirm_sheet, go, open_sheet, set, switch_row},
};
use crate::{
    locale::{phrase, t},
    pages::PageSnapshot,
    private_data::RecordKind,
    window::BrowserWindow,
};

/// The question before the blocker's report is cleared.
const REPORT_CLEAR: &str = "shields-report-clear";

/// What puts a check right: a setting to turn on, or a page to review.
enum Fix {
    TurnOn(&'static str),
    Review(&'static str),
}

/// The safety check: each check met, or with the button that puts it right.
pub(super) fn safety_check(
    snap: &PageSnapshot,
    look: &Look,
    cx: &Context<BrowserWindow>,
) -> Option<AnyElement> {
    if snap.guest {
        return None;
    }
    let (tk, medium) = (look.tk, look.medium);
    let web = &snap.preferences.web;
    let weak_sign_ins = snap
        .private_rows
        .iter()
        .filter(|record| record.kind == RecordKind::Login && record.warning.is_some())
        .count();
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
    let checks = [
        (
            "Ad and tracker blocking",
            "Ads and trackers are stopped before they load.",
            snap.shields.rules.enabled,
            Fix::TurnOn("shields-enabled"),
        ),
        (
            "Third-party cookies",
            "Cookies from other sites are blocked, except on the sites you listed.",
            web.block_third_party_cookies,
            Fix::TurnOn("third-party-cookies"),
        ),
        (
            "Secure connections",
            "Web addresses are upgraded to HTTPS.",
            web.https_only,
            Fix::TurnOn("https-only"),
        ),
        (
            "Dangerous-site warning",
            "A page that phishing and malware lists name is not opened without a warning.",
            web.safe_browsing,
            Fix::TurnOn("safe-browsing"),
        ),
        (
            "Update check",
            "Sid looks for a newer release once a day and tells you in About.",
            snap.preferences.auto_check_updates,
            Fix::TurnOn("auto-check-updates"),
        ),
        (
            "Saved sign-ins",
            "No saved sign-in has a weak, reused or breached password.",
            weak_sign_ins == 0,
            Fix::Review("sid://settings/sign-in"),
        ),
        (
            "Camera, microphone and location",
            "No site has been given your camera, microphone or location for good.",
            powerful_sites == 0,
            Fix::Review("sid://settings/content"),
        ),
    ];
    let summary = if checks.iter().all(|check| check.2) {
        "Everything below is as it should be."
    } else {
        "Some of these need a look: they have a button."
    };
    let mut rows = vec![row(
        tk,
        medium,
        t("Safety check"),
        Some(t(summary).into()),
        Vec::new(),
    )];
    for (index, (title, detail, good, fix)) in checks.into_iter().enumerate() {
        let control = if good {
            icon(
                "settings/check-circle-fill",
                control::STATUS_ICON,
                tk.success,
            )
            .into_any_element()
        } else {
            let (label, press) = match fix {
                Fix::TurnOn(key) => ("Turn on", set(cx, key, "on")),
                Fix::Review(address) => ("Review", go(cx, address)),
            };
            button(tk, medium, ("safety-check-fix", index), t(label), press).into_any_element()
        };
        rows.push(row(
            tk,
            medium,
            t(title),
            Some(t(detail).into()),
            vec![control],
        ));
    }
    Some(card(tk, rows).into_any_element())
}

/// The blocker: on or off, its lists, the sites it spares, and its report.
pub(super) fn blocker(
    snap: &PageSnapshot,
    look: &Look,
    cx: &Context<BrowserWindow>,
) -> Vec<AnyElement> {
    let (tk, medium) = (look.tk, look.medium);
    let shields = &snap.shields;
    let status = &shields.status;
    let update = if status.updating {
        button(tk, medium, "shields-update", t("Checking…"), |_, _, _| {}).disabled(true)
    } else {
        button(
            tk,
            medium,
            "shields-update",
            t("Update Now"),
            set(cx, "shields-update", "update"),
        )
    };
    let mut rows = vec![
        switch_row(
            look,
            cx,
            "shields-enabled",
            (
                "Block ads and trackers",
                Some(t("Before they are downloaded, with Brave's own blocker and the lists it starts with: pages load faster and with less memory. The shield beside the address turns it off for one site.").into()),
            ),
            shields.rules.enabled,
        ),
        row(
            tk,
            medium,
            t("Lists"),
            Some(lists_said(status.updated, status.problem.as_deref()).into()),
            vec![update.into_any_element()],
        ),
    ];
    for (index, site) in shields.rules.allowed_sites.iter().enumerate() {
        let again = button(
            tk,
            medium,
            ("shields-block-site", index),
            t("Block Again"),
            set(cx, "shields-block-site", site.clone()),
        );
        rows.push(row(
            tk,
            medium,
            site.clone(),
            Some(t("Ads and trackers are not blocked on this site.").into()),
            vec![again.into_any_element()],
        ));
    }
    vec![card(tk, rows).into_any_element(), report(snap, look, cx)]
}

/// What is said of the blocker's lists: which they are, when they were checked, what went wrong.
fn lists_said(updated: Option<SystemTime>, problem: Option<&str>) -> String {
    let mut said =
        t("EasyList, EasyPrivacy, uBlock Origin Unbreak and Cookie notices, checked once a day.")
            .to_owned();
    if let Some(updated) = updated {
        said.push(' ');
        said.push_str(&phrase(
            "Last checked {}.",
            &[&crate::relative::ago(updated)],
        ));
    }
    if let Some(problem) = problem {
        said.push(' ');
        said.push_str(problem);
    }
    said
}

/// What the blocker stopped, by day: shares of requests, the last 14 days as bars, the hosts it
/// stopped most, and the way to clear it.
fn report(snap: &PageSnapshot, look: &Look, cx: &Context<BrowserWindow>) -> AnyElement {
    let (tk, medium) = (look.tk, look.medium);
    let report = &snap.shield_report;
    let intro = "What the blocker stopped in this profile's normal windows, by day. Only counts and the hosts that were blocked are kept, for 90 days at most; private windows add nothing.";
    if report.is_empty() {
        let said = phrase("Nothing has been counted yet. {}", &[&t(intro)]);
        return card(
            tk,
            vec![row(tk, medium, t("Report"), Some(said.into()), Vec::new())],
        )
        .into_any_element();
    }
    let today = crate::window::local_now().date();
    let first = |days: i64| (today - time::Duration::days(days - 1)).to_string();
    let share = |(blocked, requests): (u64, u64)| -> SharedString {
        match (blocked * 100 + requests / 2).checked_div(requests) {
            None => t("Nothing yet").into(),
            Some(percent) => {
                phrase("{} of {} requests ({}%)", &[&blocked, &requests, &percent]).into()
            }
        }
    };
    let mut rows = vec![row(
        tk,
        medium,
        t("Report"),
        Some(t(intro).into()),
        Vec::new(),
    )];
    for (label, days) in [("Today", 1), ("Last 7 days", 7), ("Last 30 days", 30)] {
        let figures = share(report.totals_since(&first(days)));
        rows.push(row(
            tk,
            medium,
            t(label),
            None,
            vec![Value::new(plain(tk), figures).into_any_element()],
        ));
    }
    let by_day: HashMap<_, _> = report.blocked_by_day(&first(14)).into_iter().collect();
    let days: Vec<(SharedString, u64)> = (0..14)
        .rev()
        .map(|ago| {
            let date = (today - time::Duration::days(ago)).to_string();
            let stopped = by_day.get(date.as_str()).copied().unwrap_or(0);
            (date.into(), stopped)
        })
        .collect();
    rows.push(
        div()
            .px(spacing::PAD_X)
            .py(spacing::PAD_Y)
            .child(Bars::new(plain(tk), days))
            .into_any_element(),
    );
    let top = report.top_hosts_since(&first(30), 8);
    if !top.is_empty() {
        rows.push(row(
            tk,
            medium,
            t("Stopped most in the last 30 days"),
            None,
            Vec::new(),
        ));
        for (host, count) in top {
            rows.push(row(
                tk,
                medium,
                host,
                None,
                vec![Value::new(plain(tk), count.to_string()).into_any_element()],
            ));
        }
    }
    let clear = button(
        tk,
        medium,
        "shields-report-clear",
        t("Clear Report"),
        open_sheet(cx, REPORT_CLEAR),
    );
    rows.push(row(
        tk,
        medium,
        t("Clear report"),
        Some(t("Forget the days counted so far.").into()),
        vec![clear.into_any_element()],
    ));
    card(tk, rows).into_any_element()
}

/// The question before the blocker's report is cleared, when it is the sheet open.
pub(super) fn sheet(
    open: &SharedString,
    look: &Look,
    cx: &Context<BrowserWindow>,
) -> Option<AnyElement> {
    (open.as_ref() == REPORT_CLEAR).then(|| {
        confirm_sheet(
            look,
            cx,
            ("shields-report-clear", "confirm"),
            ("Clear Report", "Clear the blocker’s report?"),
        )
    })
}
