//! Privacy and Security's parts that go through a server: crash reports, email aliases and IP
//! protection, as the page draws them (`pages/settings/privacy/{crash_reports,aliases,
//! ip_protection}.rs`).

use browser_core::IpProtectionMode;
use design_ui::Value;
use gpui::{AnyElement, Context, SharedString, prelude::*, px};
use proxy_relay::sid::Status;

use super::{
    super::{
        Look,
        parts::{button, card, group, link_row, plain, row},
        wire::{chips_row, confirm_sheet, form_row, go, open_sheet, set, switch_row},
    },
    one_field,
};
use crate::{
    locale::{phrase, t},
    pages::PageSnapshot,
    window::{BrowserWindow, SettingsForm},
};

/// The question before an email alias is deleted: its id after this.
const ALIAS_DELETE: &str = "alias-delete:";

/// When Sid may send a report after a crash, what it sends, the reports waiting, and where to.
pub(super) fn crash_reports(
    snap: &PageSnapshot,
    look: &Look,
    cx: &Context<BrowserWindow>,
) -> Option<AnyElement> {
    if snap.guest {
        return None;
    }
    let (tk, medium) = (look.tk, look.medium);
    let view = &snap.crash_reports;
    let mut rows = vec![
        chips_row(
            look,
            cx,
            "crash-report-consent",
            (
                "Crash reports",
                Some(t("Choose whether Sid may upload a report after a crash. Dumps from sessions with private browsing stay on this device.").into()),
            ),
            &[
                ("ask", "Ask first"),
                ("always", "Always send"),
                ("never", "Never send"),
            ],
            view.consent.key(),
            false,
        ),
        row(
            tk,
            medium,
            t("What is sent"),
            Some(t(crate::app::crash_reports::contents()).into()),
            Vec::new(),
        ),
    ];
    if view.pending.is_empty() {
        rows.push(row(
            tk,
            medium,
            t("Pending crash reports"),
            Some(t("No crash reports are waiting to be sent.").into()),
            Vec::new(),
        ));
    } else {
        let send = if view.sending {
            Value::new(plain(tk), t("Sending a crash report…")).into_any_element()
        } else {
            button(
                tk,
                medium,
                "crash-report-send",
                t("Send pending reports"),
                set(cx, "crash-report-send", "send"),
            )
            .into_any_element()
        };
        rows.push(row(
            tk,
            medium,
            t("Pending crash reports"),
            view.problem.map(|problem| t(problem).into()),
            vec![send],
        ));
        for (index, report) in view.pending.iter().enumerate() {
            let at = time::OffsetDateTime::from_unix_timestamp(report.time as i64)
                .ok()
                .map(|date| date.date().to_string())
                .unwrap_or_default();
            let delete = button(
                tk,
                medium,
                ("crash-report-delete", index),
                t("Delete"),
                set(cx, "crash-report-delete", report.id.clone()),
            );
            rows.push(row(
                tk,
                medium,
                t("Crash report"),
                Some(phrase("{} · {} KB", &[&at, &report.size.div_ceil(1024)]).into()),
                vec![delete.into_any_element()],
            ));
        }
    }
    let server = SettingsForm {
        id: "crash-report-configure".into(),
        key: "crash-report-configure",
        fixed: Vec::new(),
        fields: vec![
            ("address", SharedString::from(view.endpoint.clone())),
            ("key", SharedString::default()),
        ],
    };
    rows.push(form_row(
        look,
        cx,
        (
            "Crash report server",
            Some(t("Advanced. Leave the key blank to keep the current key.").into()),
        ),
        &server,
        &[
            ("address", "https://", px(200.)),
            ("key", t("Crash report ingest key"), px(160.)),
        ],
        "Save",
    ));
    Some(card(tk, rows).into_any_element())
}

/// Email aliases, forwarded through Sid's alias server: its address, the forwarding address, and
/// each alias to copy, turn on or off, or delete.
pub(super) fn aliases(
    snap: &PageSnapshot,
    look: &Look,
    cx: &Context<BrowserWindow>,
) -> Option<AnyElement> {
    if snap.guest {
        return None;
    }
    let (tk, medium) = (look.tk, look.medium);
    let view = &snap.aliases;
    let mut rows = vec![form_row(
        look,
        cx,
        ("Email alias server", None),
        &one_field("alias-server", view.endpoint.clone()),
        &[("value", "https://", px(220.))],
        "Save",
    )];
    let said = |words: &'static str| {
        row(
            tk,
            medium,
            t("Email aliases"),
            Some(t(words).into()),
            Vec::new(),
        )
    };
    if !view.signed_in {
        rows.push(link_row(
            tk,
            medium,
            "alias-sign-in",
            (t("Sign in to use email aliases.").into(), None),
            None,
            go(cx, "sid://settings/account"),
        ));
    } else if view.endpoint.is_empty() {
        rows.push(said("Set up an email alias server and sign in first."));
    } else if view.busy {
        rows.push(said("Updating email aliases…"));
    } else {
        let refresh = button(
            tk,
            medium,
            "alias-refresh",
            t("Refresh"),
            set(cx, "alias-refresh", "refresh"),
        );
        rows.push(row(
            tk,
            medium,
            t("Email aliases"),
            None,
            vec![refresh.into_any_element()],
        ));
        if let Some(list) = view.list.as_ref() {
            let target: SharedString = list.address.verified.as_deref().map_or_else(
                || t("No forwarding address is verified.").into(),
                |address| phrase("Forwarding to {}", &[&address]).into(),
            );
            rows.push(form_row(
                look,
                cx,
                ("Forwarding address", Some(target)),
                &one_field("alias-verify", ""),
                &[("value", "name@example.com", px(200.))],
                "Verify address",
            ));
            if let Some(pending) = list.address.pending.as_ref() {
                let resend = button(
                    tk,
                    medium,
                    "alias-resend",
                    t("Resend verification"),
                    set(cx, "alias-resend", "resend"),
                );
                rows.push(row(
                    tk,
                    medium,
                    t("Verification pending"),
                    Some(phrase("Check your email at {}", &[pending]).into()),
                    vec![resend.into_any_element()],
                ));
            }
            let count: SharedString =
                phrase("{} of {} aliases used", &[&list.aliases.len(), &list.limit]).into();
            if list.aliases.len() < list.limit {
                rows.push(form_row(
                    look,
                    cx,
                    ("Create a new email alias", Some(count)),
                    &one_field("alias-create", ""),
                    &[("value", t("Optional label"), px(180.))],
                    "Create alias",
                ));
            } else {
                rows.push(row(
                    tk,
                    medium,
                    t("Create a new email alias"),
                    Some(count),
                    Vec::new(),
                ));
            }
            for (index, alias) in list.aliases.iter().enumerate() {
                rows.push(alias_row(index, alias, look, cx));
            }
        }
    }
    let line = t(
        "Mail is forwarded through the Sid alias server. The server can see messages while forwarding them.",
    );
    Some(group(tk, t("Email aliases"), line, card(tk, rows)).into_any_element())
}

/// An email alias: its label and address, whether it is on, when it was made and how much it
/// forwarded, and its buttons.
fn alias_row(
    index: usize,
    alias: &crate::services::alias::Alias,
    look: &Look,
    cx: &Context<BrowserWindow>,
) -> AnyElement {
    let (tk, medium) = (look.tk, look.medium);
    let made = time::OffsetDateTime::from_unix_timestamp(alias.created_at as i64)
        .ok()
        .map(|at| at.date().to_string())
        .unwrap_or_default();
    let title = if alias.label.is_empty() {
        alias.address.clone()
    } else {
        format!("{} · {}", alias.label, alias.address)
    };
    let state = t(if alias.enabled { "On" } else { "Off" });
    let detail = phrase(
        "{} · Created {} · Forwarded {}",
        &[&state, &made, &alias.forwarded],
    );
    let toggle = if alias.enabled { "off" } else { "on" };
    let controls = vec![
        button(
            tk,
            medium,
            ("alias-copy", index),
            t("Copy"),
            set(cx, "alias-copy", alias.id.clone()),
        )
        .into_any_element(),
        button(
            tk,
            medium,
            ("alias-toggle", index),
            t(if alias.enabled { "Turn off" } else { "Turn on" }),
            set(cx, "alias-toggle", format!("{}:{toggle}", alias.id)),
        )
        .into_any_element(),
        button(
            tk,
            medium,
            ("alias-delete", index),
            t("Delete"),
            open_sheet(cx, format!("{ALIAS_DELETE}{}", alias.id)),
        )
        .into_any_element(),
    ];
    row(tk, medium, title, Some(detail.into()), controls)
}

/// IP protection: what goes through Sid's relay, what it needs first, how it is, and its address.
pub(super) fn ip_protection(
    snap: &PageSnapshot,
    look: &Look,
    cx: &Context<BrowserWindow>,
) -> Option<AnyElement> {
    if snap.guest {
        return None;
    }
    let (tk, medium) = (look.tk, look.medium);
    let view = &snap.ip_protection;
    let settings = &view.settings;
    let mut rows = Vec::new();
    if view.custom_proxy {
        rows.push(row(
            tk,
            medium,
            t("Profile proxy is active"),
            Some(t("Turn off the profile proxy before using IP protection.").into()),
            Vec::new(),
        ));
    } else if !view.signed_in {
        rows.push(link_row(
            tk,
            medium,
            "ip-protection-sign-in",
            (t("Sign in to turn on IP protection.").into(), None),
            None,
            go(cx, "sid://settings/account"),
        ));
    }
    rows.push(chips_row(
        look,
        cx,
        "ip-protection-mode",
        (
            "Protection mode",
            Some(t("All browsing traffic is blocked if the relay is unavailable.").into()),
        ),
        &[
            ("off", "Off"),
            ("trackers", "Trackers only"),
            ("all", "All browsing traffic"),
        ],
        settings.mode.key(),
        view.custom_proxy,
    ));
    if settings.mode == IpProtectionMode::Trackers {
        rows.push(switch_row(
            look,
            cx,
            "ip-protection-fallback",
            (
                "Connect directly when the relay is unavailable",
                Some(
                    t("Known trackers can see your IP address when a direct connection is used.")
                        .into(),
                ),
            ),
            settings.direct_on_failure,
        ));
    }
    if let Some(status) = view.status {
        let state = match status {
            Status::Idle => "Waiting for a connection",
            Status::NeedToken => "Waiting for a relay token",
            Status::Connected => "Connected to the Sid relay",
            Status::Unavailable => "Could not connect to the Sid relay",
            Status::DirectFallback => "Direct connection in use",
        };
        let relayed = phrase("{} KB relayed", &[&(view.bytes / 1024)]);
        rows.push(row(
            tk,
            medium,
            t("IP protection status"),
            Some(t(state).into()),
            vec![Value::new(plain(tk), relayed).into_any_element()],
        ));
    }
    rows.push(form_row(
        look,
        cx,
        (
            "IP protection relay",
            Some(t("Use the HTTPS endpoint of the Sid relay.").into()),
        ),
        &one_field("ip-protection-relay", view.endpoint.clone()),
        &[("value", "https://", px(220.))],
        "Save",
    ));
    let line = t(
        "The relay hides your IP address from sites. Its operator can see your IP address and your destination.",
    );
    Some(group(tk, t("IP protection"), line, card(tk, rows)).into_any_element())
}

/// The question before an email alias is deleted, when it is the sheet open.
pub(super) fn sheet(
    open: &SharedString,
    look: &Look,
    cx: &Context<BrowserWindow>,
) -> Option<AnyElement> {
    let id = open.strip_prefix(ALIAS_DELETE)?;
    Some(confirm_sheet(
        look,
        cx,
        ("alias-delete", id.to_owned()),
        ("Delete", "Delete this email alias?"),
    ))
}
