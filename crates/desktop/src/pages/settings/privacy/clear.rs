use super::super::{PageSnapshot, controls::*, esc};
use crate::pages::data_range::OPTIONS;

pub(super) fn card_for(snap: &PageSnapshot) -> String {
    let history = format!("{} pages remembered by this profile.", snap.history.len());
    let mut fields = [
        ("history", "Browsing history", history.as_str(), true),
        (
            "downloads",
            "Download history",
            "Remove the list of downloads. Files stay on this computer.",
            true,
        ),
        (
            "cookies",
            "Cookies",
            "You may be signed out of websites.",
            false,
        ),
        (
            "cache",
            "Cached images and files",
            "Some pages may load more slowly on your next visit.",
            true,
        ),
    ]
    .map(|(key, title, detail, checked)| check(key, title, detail, checked))
    .concat();
    if !snap.guest {
        for (key, label, detail) in [
            (
                "saved-logins",
                "Saved passwords",
                "Remove passwords and usernames from this profile.",
            ),
            (
                "saved-cards",
                "Payment methods",
                "Remove cards saved for Autofill.",
            ),
            (
                "saved-addresses",
                "Addresses",
                "Remove addresses saved for Autofill.",
            ),
            (
                "site-permissions",
                "Site permissions",
                "Reset each site’s choices to the profile defaults.",
            ),
        ] {
            fields.push_str(&check(key, label, detail, false));
        }
    }

    let range = select("range", "Time range", &OPTIONS, "0");
    let heading = row("Clear browsing data", "", &range);
    let button = sheet(
        "Clear data…",
        "Clear browsing data?",
        "This removes the selected data from this profile.",
        &format!(
            r#"<div class="sheet-actions">{}<button class="button primary" type="submit" name="value" value="confirm">Clear data</button></div>"#,
            cancel_button(),
        ),
        None,
    );
    let action = esc(&action("clear-data", "privacy"));
    card(&format!(
        r#"<form action="{action}" method="post" data-clear-data><!--sid-form-token-->{heading}<p class="detail clear-range-note" data-clear-range-note hidden>Recent ranges apply to browsing and download history. Choose All time to clear the other categories.</p>{fields}<div class="row row-end">{button}</div></form>"#,
    ))
}

fn check(key: &str, title: &str, detail: &str, checked: bool) -> String {
    let checked = if checked { " checked" } else { "" };
    let all_time = if matches!(key, "history" | "downloads") {
        ""
    } else {
        " data-all-time"
    };
    format!(
        r#"<label class="row">{}<input type="checkbox" name="{key}"{checked}{all_time}></label>"#,
        description(title, detail)
    )
}
