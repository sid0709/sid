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
            esc("Checking…")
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
    card(&rows)
}

fn lists_detail(updated: Option<SystemTime>, problem: Option<&str>) -> String {
    let mut detail = "EasyList, EasyPrivacy, uBlock Origin Unbreak, checked once a day.".to_owned();
    if let Some(updated) = updated {
        detail.push_str(&format!(" Last checked {}.", crate::relative::ago(updated)));
    }
    if let Some(problem) = problem {
        detail.push(' ');
        detail.push_str(problem);
    }
    detail
}
