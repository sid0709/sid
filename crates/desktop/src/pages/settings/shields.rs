use std::time::SystemTime;

use super::{PageSnapshot, controls::*, esc};

pub(super) fn page(snap: &PageSnapshot) -> String {
    let shields = &snap.shields;
    let blocking = row(
        "Block ads and trackers",
        "Before they are downloaded, with Brave's own blocker and the lists it starts with: pages load faster and with less memory. The shield beside the address turns it off for one site.",
        &switch(
            "shields-enabled",
            "privacy",
            "Block ads and trackers",
            shields.rules.enabled,
        ),
    );
    let status = &shields.status;
    let detail = lists_detail(status.updated, status.problem.as_deref());
    let update = if status.updating {
        format!(
            r#"<button class="button" type="button" disabled>{}</button>"#,
            esc(crate::locale::t("Checking…"))
        )
    } else {
        submit("shields-update", "update", "privacy", "Update Now")
    };
    let mut rows = blocking + &row("Lists", &detail, &update);
    for site in &shields.rules.allowed_sites {
        rows.push_str(&row(
            site,
            "Ads and trackers are not blocked on this site.",
            &submit("shields-block-site", site, "privacy", "Block Again"),
        ));
    }
    card(&rows) + &report(snap)
}

/// What the blocker stopped over the last days, from the profile's report.
fn report(snap: &PageSnapshot) -> String {
    let report = &snap.shield_report;
    let intro = "What the blocker stopped in this profile's normal windows, by day. Only counts and the hosts that were blocked are kept, for 90 days at most; private windows add nothing.";
    if report.is_empty() {
        return card(&row(
            "Report",
            phrase(
                "Nothing has been counted yet. {}",
                &[&crate::locale::t(intro)],
            ),
            "",
        ));
    }
    let today = crate::window::local_now().date();
    let first = |days: i64| (today - time::Duration::days(days - 1)).to_string();
    let share = |(blocked, requests): (u64, u64)| {
        if requests == 0 {
            Text::Words("Nothing yet")
        } else {
            phrase(
                "{} of {} requests ({}%)",
                &[
                    &blocked,
                    &requests,
                    &((blocked * 100 + requests / 2) / requests),
                ],
            )
        }
    };
    let mut rows = row("Report", intro, "");
    for (label, days) in [("Today", 1), ("Last 7 days", 7), ("Last 30 days", 30)] {
        let figures = share(report.totals_since(&first(days))).html();
        rows.push_str(&row(label, "", &format!("<span>{figures}</span>")));
    }
    let by_day: std::collections::HashMap<_, _> =
        report.blocked_by_day(&first(14)).into_iter().collect();
    let days: Vec<(String, u64)> = (0..14)
        .rev()
        .map(|ago| {
            let date = (today - time::Duration::days(ago)).to_string();
            let stopped = by_day.get(date.as_str()).copied().unwrap_or(0);
            (date, stopped)
        })
        .collect();
    let tallest = days
        .iter()
        .map(|(_, stopped)| *stopped)
        .max()
        .unwrap_or(0)
        .max(1);
    let bars: String = days
        .iter()
        .map(|(date, stopped)| {
            let height = (stopped * 100 / tallest).max(if *stopped > 0 { 4 } else { 1 });
            let opacity = if *stopped > 0 { "1" } else { "0.25" };
            format!(
                r#"<span title="{}" style="flex:1;height:{height}%;min-height:2px;background:var(--accent);opacity:{opacity};border-radius:2px"></span>"#,
                phrase("{}: {} stopped", &[date, stopped]).html(),
            )
        })
        .collect();
    rows.push_str(&format!(
        r#"<div class="row"><div role="img" aria-label="{}" style="display:flex;align-items:flex-end;gap:3px;height:56px;width:100%">{bars}</div></div>"#,
        esc(crate::locale::t("Requests stopped on each of the last 14 days")),
    ));
    let top = report.top_hosts_since(&first(30), 8);
    if !top.is_empty() {
        rows.push_str(&row("Stopped most in the last 30 days", "", ""));
        for (host, count) in top {
            rows.push_str(&row(&host, "", &format!("<span>{count}</span>")));
        }
    }
    rows.push_str(&row(
        "Clear report",
        "Forget the days counted so far.",
        &confirm(
            "shields-report-clear",
            "confirm",
            "privacy",
            "Clear Report",
            "Clear the blocker’s report?",
        ),
    ));
    card(&rows)
}

fn lists_detail(updated: Option<SystemTime>, problem: Option<&str>) -> String {
    let mut detail = crate::locale::t(
        "EasyList, EasyPrivacy, uBlock Origin Unbreak and Cookie notices, checked once a day.",
    )
    .to_owned();
    if let Some(updated) = updated {
        detail.push(' ');
        detail.push_str(phrase("Last checked {}.", &[&crate::relative::ago(updated)]).plain());
    }
    if let Some(problem) = problem {
        detail.push(' ');
        detail.push_str(problem);
    }
    detail
}
