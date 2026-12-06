use super::super::{PageSnapshot, controls::*, esc};
use crate::pages::data_range::OPTIONS;

pub(super) fn card_for(snap: &PageSnapshot) -> String {
    let history = phrase(
        "{} pages remembered by this profile.",
        &[&snap.history.len()],
    );
    let mut fields = check("history", "Browsing history", history, true);
    fields += &[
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
            "Clears the entire cache for any time range. Some pages may load more slowly on your next visit.",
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
            r#"<div class="sheet-actions">{}<button class="button primary" type="submit" name="value" value="confirm">{}</button></div>"#,
            cancel_button(),
            esc(crate::locale::t("Clear data")),
        ),
        None,
    );
    let action = esc(&action("clear-data", "privacy"));
    let note = esc(crate::locale::t(
        "A recent range limits browsing history, download history and cookies to that period. Choose All time to remove saved data and reset site permissions.",
    ));
    card(&format!(
        r#"<form action="{action}" method="post" data-clear-data><!--sid-form-token-->{heading}<p class="detail clear-range-note" data-clear-range-note hidden>{note}</p>{fields}<div class="row row-end">{button}</div></form>"#,
    ))
}

fn check<'a>(
    key: &str,
    title: impl IntoText<'a>,
    detail: impl IntoText<'a>,
    checked: bool,
) -> String {
    let checked = if checked { " checked" } else { "" };
    let all_time = if matches!(key, "history" | "downloads" | "cookies" | "cache") {
        ""
    } else {
        " data-all-time"
    };
    format!(
        r#"<label class="row">{}<input type="checkbox" name="{key}"{checked}{all_time}></label>"#,
        description(title, detail)
    )
}

#[cfg(test)]
mod tests {
    use browser_core::Profile;

    use super::card_for;

    #[test]
    fn cache_is_available_for_recent_ranges_but_saved_data_waits_for_all_time() {
        let snap = crate::pages::snapshot(&Profile::default(), false, "", "", false, true);
        let html = card_for(&snap);
        let input = |name: &str| {
            let start = html
                .find(&format!(r#"name="{name}""#))
                .unwrap_or_else(|| panic!("no {name} in the card"));
            &html[start..start + html[start..].find('>').unwrap()]
        };
        for name in ["history", "downloads", "cookies", "cache"] {
            assert!(!input(name).contains("data-all-time"), "{name}");
        }
        for name in [
            "saved-logins",
            "saved-cards",
            "saved-addresses",
            "site-permissions",
        ] {
            assert!(input(name).contains("data-all-time"), "{name}");
        }
        assert!(html.contains("Clears the entire cache for any time range"));
        assert!(html.contains("download history and cookies to that period"));
    }
}
