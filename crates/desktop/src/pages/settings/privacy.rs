use super::{PageSnapshot, controls::*, esc};

pub(super) fn privacy(snap: &PageSnapshot) -> String {
    let clear = clear_data(snap);
    let web = &snap.preferences.web;
    let exceptions: String = snap
        .site
        .cookie_exceptions
        .iter()
        .map(|origin| {
            row(
                origin,
                "",
                &submit("cookie-exception-remove", origin, "privacy", "Remove"),
            )
        })
        .collect();
    let cookies = group(
        "Third-party cookies",
        "",
        &[
            row(
                "Block third-party cookies",
                "Limit cookies from other sites on pages you visit.",
                &switch(
                    "third-party-cookies",
                    "privacy",
                    "Block third-party cookies",
                    web.block_third_party_cookies,
                ),
            ),
            row(
                "Sites allowed to use third-party cookies",
                "",
                &form(
                    "cookie-exception",
                    "privacy",
                    &input("value", "Site address", "", "example.com"),
                    "Add",
                ),
            ),
            exceptions,
        ]
        .concat(),
    );
    let privacy = card(
        &[
            row(
                "Send a “Do Not Track” request",
                "Websites decide how to respond to the request.",
                &switch("dnt", "privacy", "Do Not Track", web.do_not_track),
            ),
            row_link(
                "Site Settings",
                "Manage permissions and site exceptions.",
                "sid://settings/content",
            ),
            row_link("Browsing history", "", "sid://history"),
        ]
        .concat(),
    );
    [clear, cookies, privacy].concat()
}

fn clear_data(snap: &PageSnapshot) -> String {
    let history = format!("{} pages remembered by this profile.", snap.history.len());
    let fields: String = [
        ("history", "Browsing history", history.as_str()),
        (
            "downloads",
            "Download history",
            "Remove entries from the Downloads page. Downloaded files are kept.",
        ),
        ("cookies", "Cookies", "You may be signed out of websites."),
        (
            "cache",
            "Cached images and files",
            "Some pages may load more slowly on your next visit.",
        ),
    ]
    .into_iter()
    .map(|(key, label, detail)| {
        format!(
            r#"<label class="row">{}<input type="checkbox" name="{key}"></label>"#,
            description(label, detail)
        )
    })
    .collect();
    let action = action("clear-data", "privacy");
    format!(
        r#"<section class="section"><div class="section-head"><h2>Clear browsing data</h2><p>Choose the data to remove from this profile across all time.</p></div><div class="card"><form action="{}" method="post"><!--sid-form-token-->{fields}<div class="row"><details class="confirm"><summary class="button">Clear data…</summary><div><p>Clear the selected data?</p><button class="button" name="value" value="confirm">Clear data</button></div></details></div></form></div></section>"#,
        esc(&action),
    )
}
