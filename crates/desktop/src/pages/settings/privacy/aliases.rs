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

#[cfg(test)]
mod tests {
    use crate::{
        locale::testing::drawn_in,
        services::alias::{Address, Alias, List},
    };

    #[test]
    fn verified_aliases_render_in_both_languages_and_stay_out_of_private_settings() {
        let mut snap = crate::pages::snapshot(
            &browser_core::Profile::default(),
            false,
            "Work",
            "/tmp/sid",
            false,
            false,
        );
        snap.aliases = crate::window::AliasView {
            endpoint: "https://aliases.example.test".into(),
            signed_in: true,
            busy: false,
            list: Some(List {
                limit: 20,
                address: Address {
                    verified: Some("s***@example.test".into()),
                    pending: Some("n***@example.test".into()),
                },
                aliases: vec![Alias {
                    id: "test-1".into(),
                    address: "mask@example.test".into(),
                    label: "<Shop>".into(),
                    enabled: true,
                    created_at: 1_700_000_000,
                    forwarded: 3,
                }],
            }),
        };
        let (en, _) = drawn_in(false, || super::page(&snap));
        assert!(en.contains("Forwarding to s***@example.test"));
        assert!(en.contains("&lt;Shop&gt;"));
        let (ko, words) = drawn_in(true, || super::page(&snap));
        assert!(words.is_empty(), "missing Korean {words:?}");
        assert!(ko.contains("이메일 별칭"));
        snap.guest = true;
        assert!(super::page(&snap).is_empty());
    }
}
