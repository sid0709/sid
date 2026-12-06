use std::collections::BTreeSet;

use browser_core::{SitePermission, SiteRule, site_origin};

use super::{PageSnapshot, *};

const CONTENT: [(&str, &str); 3] = [
    ("javascript", "JavaScript"),
    ("images", "Images"),
    ("popups", "Pop-ups and redirects"),
];

pub(super) fn exceptions(snap: &PageSnapshot) -> String {
    let existing: String = snap
        .site
        .rules
        .keys()
        .map(|origin| row_link(origin, "", &site_link(origin)))
        .collect();
    group(
        "Add a site",
        "Choose a different permission for this website.",
        &[
            row("Site exception", "", &site_permission_form("", "", None)),
            existing,
            row(
                "Forget every site’s choices",
                "Reset site permission, cookie and zoom exceptions.",
                &confirm(
                    "site-forget-all",
                    "confirm",
                    "content",
                    "Forget all",
                    "Remove all custom site choices?",
                ),
            ),
        ]
        .concat(),
    )
}

pub(super) fn zoom(snap: &PageSnapshot) -> String {
    let sites: String = snap
        .preferences
        .web
        .site_zoom
        .iter()
        .map(|(origin, zoom)| {
            row(
                origin,
                &format!("{zoom}%"),
                &submit("site-zoom-remove", origin, "content", "Remove"),
            )
        })
        .collect();
    group(
        "Zoom",
        "Set the page zoom for a particular site.",
        &[row("Add a zoom exception", "", &zoom_form("", None)), sites].concat(),
    )
}

pub(super) fn all_sites(snap: &PageSnapshot) -> String {
    let sites: BTreeSet<String> = snap
        .history
        .iter()
        .map(|visit| visit.address.as_str())
        .chain(snap.site.rules.keys().map(String::as_str))
        .chain(snap.site.cookie_exceptions.iter().map(String::as_str))
        .chain(snap.preferences.web.site_zoom.keys().map(String::as_str))
        .filter_map(site_origin)
        .collect();
    if sites.is_empty() {
        return group(
            "All sites",
            "",
            &row(
                "No sites yet",
                "Visited sites and site exceptions appear here.",
                "",
            ),
        );
    }
    let rows: String = sites
        .iter()
        .map(|origin| row_link(origin, "", &site_link(origin)))
        .collect();
    group(
        "All sites",
        "Sites in this profile’s browsing history or with their own settings.",
        &format!(
            r#"<div class="row"><input class="field" type="search" aria-label="{search}" placeholder="{search}" data-filter-sites></div><div data-site-list>{rows}</div>"#,
            search = esc(crate::locale::t("Search sites")),
        ),
    )
}

pub(super) fn site(snap: &PageSnapshot, origin: &str) -> String {
    let default = SiteRule::default();
    let rule = snap.site.rules.get(origin).unwrap_or(&default);
    let mut rows = String::new();
    for ((key, label), setting) in
        CONTENT
            .into_iter()
            .zip([rule.javascript, rule.images, rule.popups])
    {
        rows.push_str(&row(label, "", &site_permission_form(origin, key, setting)));
    }
    for (kind, key, label) in SitePermission::ALL {
        rows.push_str(&row(
            label,
            "",
            &site_permission_form(origin, key, rule.permissions.get(&kind).copied()),
        ));
    }
    rows.push_str(&row(
        "Site zoom",
        "",
        &zoom_form(origin, snap.preferences.web.site_zoom.get(origin).copied()),
    ));
    rows.push_str(&row(
        "Clear site data",
        "Remove cookies and storage for this origin.",
        &confirm(
            "clear-site-data",
            origin,
            "content",
            "Clear data",
            "Clear this site's cookies and storage?",
        ),
    ));
    rows.push_str(&row(
        "Reset site choices",
        "",
        &confirm(
            "site-forget",
            origin,
            "content",
            "Reset choices",
            "Remove the custom choices for this site?",
        ),
    ));
    group(data(origin), "", &rows)
}

fn zoom_form(origin: &str, zoom: Option<u16>) -> String {
    let value = zoom.map(|zoom| zoom.to_string()).unwrap_or_default();
    let back = site_return_target(origin);
    form(
        "site-zoom",
        &back,
        &[
            if origin.is_empty() {
                input("value", "Site address", "", "example.com")
            } else {
                hidden("value", origin)
            },
            input("zoom", "Zoom percent", &value, "100"),
        ]
        .concat(),
        "Save",
    )
}

fn site_permission_form(origin: &str, kind: &str, setting: Option<bool>) -> String {
    let choice = match setting {
        None => "default",
        Some(true) => "allow",
        Some(false) => "block",
    };
    let choices = [
        ("default", "Use default"),
        ("allow", "Allow"),
        ("block", "Don’t allow"),
    ];
    let site = if origin.is_empty() {
        input("value", "Site address", "", "example.com")
    } else {
        hidden("value", origin)
    };
    let permission = if kind.is_empty() {
        let kinds: Vec<_> = CONTENT
            .into_iter()
            .chain(
                SitePermission::ALL
                    .into_iter()
                    .map(|(_, key, label)| (key, label)),
            )
            .collect();
        select("kind", "Permission", &kinds, "")
    } else {
        hidden("kind", kind)
    };
    form(
        "site-permission",
        &site_return_target(origin),
        &(site + &permission + &select("choice", "Site choice", &choices, choice)),
        "Save",
    )
}

fn site_link(origin: &str) -> String {
    let query = url::form_urlencoded::Serializer::new(String::new())
        .append_pair("origin", origin)
        .finish();
    format!("sid://settings/content/site?{query}")
}

fn site_return_target(origin: &str) -> String {
    if origin.is_empty() {
        return "content".into();
    }
    let args = url::form_urlencoded::Serializer::new(String::new())
        .append_pair("origin", origin)
        .finish();
    format!("content/site&{args}")
}
