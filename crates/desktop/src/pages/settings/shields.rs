use super::{PageSnapshot, controls::*};

pub(super) fn page(snap: &PageSnapshot) -> String {
    let shields = &snap.preferences.web.shields;
    let blocking = row(
        "Block ads and trackers",
        "Block requests that match the filter lists before the browser downloads them.",
        &switch(
            "shields-enabled",
            "privacy",
            "Block ads and trackers",
            shields.enabled,
        ),
    );
    let status = engine_cef::shields::status();
    let detail = if status.refreshing {
        "Updating EasyList, EasyPrivacy and uBlock Origin Unbreak…"
    } else if status.updated.is_some() {
        "EasyList, EasyPrivacy and uBlock Origin Unbreak. Sid checks for new lists on startup."
    } else {
        "Download EasyList, EasyPrivacy and uBlock Origin Unbreak to start blocking ads and trackers."
    };
    let lists = row(
        "Lists",
        detail,
        &submit("shields-update", "update", "privacy", "Update Now"),
    );
    let mut rows = blocking + &lists;
    for site in &shields.allowed_sites {
        rows.push_str(&row(
            site,
            "Ads and trackers are not blocked on this site.",
            &submit("shields-block-site", site, "privacy", "Block Again"),
        ));
    }
    rows.push_str(&row(
        "Allow a site",
        "Turn off blocking for a site and its subdomains.",
        &form(
            "shields-allow-site",
            "privacy",
            &input("value", "Website", "", "example.com"),
            "Allow",
        ),
    ));
    card(&rows)
}
