use super::super::{PageSnapshot, controls::*};

pub(super) fn page(snap: &PageSnapshot) -> String {
    if snap.guest {
        return String::new();
    }

    let view = &snap.aliases;
    let mut rows = row(
        "Email alias server",
        "",
        &form(
            "alias-server",
            "privacy",
            &input("value", "Email alias server", &view.endpoint, "https://"),
            "Save",
        ),
    );
    if !view.signed_in {
        rows.push_str(&row_link(
            "Sign in to use email aliases.",
            "",
            "sid://settings/account",
        ));
    } else if view.endpoint.is_empty() {
        rows.push_str(&row(
            "Email aliases",
            "Set up an email alias server and sign in first.",
            "",
        ));
    } else if view.busy {
        rows.push_str(&row("Email aliases", "Updating email aliases…", ""));
    } else {
        rows.push_str(&row(
            "Email aliases",
            "",
            &submit("alias-refresh", "refresh", "privacy", "Refresh"),
        ));
        if let Some(list) = view.list.as_ref() {
            let target = list.address.verified.as_deref().map_or_else(
                || "No forwarding address is verified.".into_text(),
                |address| phrase("Forwarding to {}", &[&address]),
            );
            rows.push_str(&row(
                "Forwarding address",
                target,
                &form(
                    "alias-verify",
                    "privacy",
                    &input("value", "Forwarding address", "", "name@example.com"),
                    "Verify address",
                ),
            ));
            if let Some(pending) = list.address.pending.as_ref() {
                rows.push_str(&row(
                    "Verification pending",
                    phrase("Check your email at {}", &[pending]),
                    &submit("alias-resend", "resend", "privacy", "Resend verification"),
                ));
            }
            let count = phrase("{} of {} aliases used", &[&list.aliases.len(), &list.limit]);
            let create = (list.aliases.len() < list.limit)
                .then(|| {
                    form(
                        "alias-create",
                        "privacy",
                        &input("value", "Alias label", "", "Optional label"),
                        "Create alias",
                    )
                })
                .unwrap_or_default();
            rows.push_str(&row("Create a new email alias", count, &create));
            for alias in &list.aliases {
                let time = time::OffsetDateTime::from_unix_timestamp(alias.created_at as i64)
                    .ok()
                    .map(|at| at.date().to_string())
                    .unwrap_or_default();
                let title = if alias.label.is_empty() {
                    alias.address.clone()
                } else {
                    format!("{} · {}", alias.label, alias.address)
                };
                let state = crate::locale::t(if alias.enabled { "On" } else { "Off" });
                let detail = phrase(
                    "{} · Created {} · Forwarded {}",
                    &[&state, &time, &alias.forwarded],
                );
                let toggle = if alias.enabled { "off" } else { "on" };
                let controls = submit("alias-copy", &alias.id, "privacy", "Copy")
                    + &submit(
                        "alias-toggle",
                        &format!("{}:{toggle}", alias.id),
                        "privacy",
                        if alias.enabled { "Turn off" } else { "Turn on" },
                    )
                    + &confirm(
                        "alias-delete",
                        &alias.id,
                        "privacy",
                        "Delete",
                        "Delete this email alias?",
                    );
                rows.push_str(&row(data(&title), detail, &controls));
            }
        }
    }
    group(
        "Email aliases",
        "Mail is forwarded through the Sid alias server. The server can see messages while forwarding them.",
        &rows,
    )
}
