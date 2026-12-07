use super::super::{PageSnapshot, controls::*, esc};
use crate::app::crash_reports;

pub(super) fn page(snap: &PageSnapshot) -> String {
    if snap.guest {
        return String::new();
    }
    let view = &snap.crash_reports;
    let mut rows = row(
        "Crash reports",
        "Choose whether Sid may upload a report after a crash. Dumps from sessions with private browsing stay on this device.",
        &segment(
            "crash-report-consent",
            "privacy",
            "Crash reports",
            &[
                ("ask", "Ask first"),
                ("always", "Always send"),
                ("never", "Never send"),
            ],
            view.consent.key(),
            false,
        ),
    );
    rows.push_str(&row("What is sent", crash_reports::contents(), ""));
    if view.pending.is_empty() {
        rows.push_str(&row(
            "Pending crash reports",
            "No crash reports are waiting to be sent.",
            "",
        ));
    } else {
        let send = if view.sending {
            esc(crate::locale::t("Sending a crash report…"))
        } else {
            submit(
                "crash-report-send",
                "send",
                "privacy",
                "Send pending reports",
            )
        };
        rows.push_str(&row(
            "Pending crash reports",
            view.problem.unwrap_or(""),
            &send,
        ));
        for report in &view.pending {
            let at = time::OffsetDateTime::from_unix_timestamp(report.time as i64)
                .ok()
                .map(|date| date.date().to_string())
                .unwrap_or_default();
            rows.push_str(&row(
                "Crash report",
                phrase("{} · {} KB", &[&at, &report.size.div_ceil(1024)]),
                &submit("crash-report-delete", &report.id, "privacy", "Delete"),
            ));
        }
    }
    let key = format!(
        r#"<input class="field" type="password" name="key" aria-label="{}" placeholder="{}" autocomplete="off" spellcheck="false" maxlength="128">"#,
        esc(crate::locale::t("Crash report ingest key")),
        esc(crate::locale::t("Crash report ingest key")),
    );
    rows.push_str(&row(
        "Crash report server",
        "Advanced. Leave the key blank to keep the current key.",
        &form(
            "crash-report-configure",
            "privacy",
            &(input("address", "Crash report server", &view.endpoint, "https://") + &key),
            "Save",
        ),
    ));
    card(&rows)
}
