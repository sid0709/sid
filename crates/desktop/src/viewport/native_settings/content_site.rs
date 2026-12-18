//! Site Settings, one site's page in GPUI (`sid://settings/content/site?origin=…`): what it may
//! do, its zoom, and clearing its data or its choices; and the forms Site Settings shares with it,
//! a site's choice of a permission and a site's zoom. Its words and changes are the page's
//! (`pages/settings/content/inventory.rs`).

use browser_core::{SitePermission, SiteRule, route, site_origin};
use gpui::{AnyElement, Context, SharedString, prelude::*, px};

use super::{
    Look,
    parts::{button, card, group, row},
    wire::{confirm_sheet, form_field, open_sheet, pick_menu, send_form},
};
use crate::{
    locale::t,
    pages::PageSnapshot,
    window::{BrowserWindow, SettingsForm},
};

/// What pages may do on every site, by their key and name.
pub(super) const CONTENT: [(&str, &str); 3] = [
    ("javascript", "JavaScript"),
    ("images", "Images"),
    ("popups", "Pop-ups and redirects"),
];

/// The sheets that ask before a site's data or choices go: the site's origin after these.
const CLEAR_SITE: &str = "clear-site-data:";
const FORGET_SITE: &str = "site-forget:";

/// The site whose page the address in front is, when it is one.
pub(super) fn site_of(address: &str) -> Option<String> {
    let Some(browser_core::Route::Page(url)) = route(address) else {
        return None;
    };
    url::form_urlencoded::parse(url.query.as_bytes())
        .find(|(key, _)| key == "origin" || key == "site")
        .and_then(|(_, value)| site_origin(&value))
}

/// The address of `origin`'s own page.
pub(super) fn site_address(origin: &str) -> String {
    let query = url::form_urlencoded::Serializer::new(String::new())
        .append_pair("origin", origin)
        .finish();
    format!("sid://settings/content/site?{query}")
}

/// A site's choice of a permission: the site (typed, unless `origin` names it), the permission
/// (picked, unless `kind` names it) and the choice, then Save.
pub(super) fn permission_controls(
    look: &Look,
    cx: &Context<BrowserWindow>,
    origin: &str,
    kind: Option<&'static str>,
    setting: Option<bool>,
) -> Vec<AnyElement> {
    let id: &'static str = if origin.is_empty() {
        "site-permission-add"
    } else {
        "site-permission"
    };
    let form_id = format!("{id}:{origin}:{}", kind.unwrap_or(""));
    let fields = &look.browser.settings_fields;
    let current = match setting {
        None => "default",
        Some(true) => "allow",
        Some(false) => "block",
    };
    let picked = |name: &'static str, first: &str| -> String {
        fields
            .pick(&form_id, name)
            .map_or_else(|| first.to_owned(), |value| value.to_string())
    };
    let choice = picked("choice", current);
    let mut fixed: Vec<(&'static str, SharedString)> = Vec::new();
    let mut typed = Vec::new();
    if origin.is_empty() {
        typed.push(("value", SharedString::default()));
    } else {
        fixed.push(("value", origin.to_owned().into()));
    }
    let kind_value = kind.map_or_else(|| picked("kind", "javascript"), str::to_owned);
    fixed.push(("kind", kind_value.clone().into()));
    fixed.push(("choice", choice.clone().into()));
    let form = SettingsForm {
        id: form_id.clone().into(),
        key: "site-permission",
        fixed,
        fields: typed,
    };
    let form_name = SharedString::from(form_id.clone());
    let mut controls = Vec::new();
    if origin.is_empty() {
        controls.push(form_field(
            look,
            cx,
            &form,
            ("value", "example.com", px(160.)),
        ));
        let kinds: Vec<(&'static str, &'static str)> = CONTENT
            .into_iter()
            .chain(
                SitePermission::ALL
                    .into_iter()
                    .map(|(_, key, label)| (key, label)),
            )
            .collect();
        controls.push(
            pick_menu(
                look,
                cx,
                (form_name.clone(), "kind", format!("{form_id}-kind").into()),
                &kinds,
                &kind_value,
            )
            .into_any_element(),
        );
    }
    controls.push(
        pick_menu(
            look,
            cx,
            (form_name, "choice", format!("{form_id}-choice").into()),
            &[
                ("default", "Use default"),
                ("allow", "Allow"),
                ("block", "Don’t allow"),
            ],
            &choice,
        )
        .into_any_element(),
    );
    controls.push(
        button(
            look.tk,
            look.medium,
            SharedString::from(format!("{form_id}-save")),
            t("Save"),
            send_form(cx, &form),
        )
        .into_any_element(),
    );
    controls
}

/// A site's zoom: the site (typed, unless `origin` names it) and the percent, then Save.
pub(super) fn zoom_controls(
    look: &Look,
    cx: &Context<BrowserWindow>,
    origin: &str,
    zoom: Option<u16>,
) -> Vec<AnyElement> {
    let held: SharedString = zoom.map(|zoom| zoom.to_string()).unwrap_or_default().into();
    let form = if origin.is_empty() {
        SettingsForm {
            id: "site-zoom-add".into(),
            key: "site-zoom",
            fixed: Vec::new(),
            fields: vec![("value", SharedString::default()), ("zoom", held)],
        }
    } else {
        SettingsForm {
            id: format!("site-zoom:{origin}").into(),
            key: "site-zoom",
            fixed: vec![("value", origin.to_owned().into())],
            fields: vec![("zoom", held)],
        }
    };
    let mut controls = Vec::new();
    if origin.is_empty() {
        controls.push(form_field(
            look,
            cx,
            &form,
            ("value", "example.com", px(160.)),
        ));
    }
    controls.push(form_field(look, cx, &form, ("zoom", "100", px(72.))));
    controls.push(
        button(
            look.tk,
            look.medium,
            SharedString::from(format!("{}-save", form.id)),
            t("Save"),
            send_form(cx, &form),
        )
        .into_any_element(),
    );
    controls
}

/// One site's page: what it may do, its zoom, and clearing its data or choices.
pub(super) fn render(
    snap: &PageSnapshot,
    look: &Look,
    cx: &Context<BrowserWindow>,
    origin: &str,
) -> Vec<AnyElement> {
    let (tk, medium) = (look.tk, look.medium);
    let default = SiteRule::default();
    let rule = snap.site.rules.get(origin).unwrap_or(&default);
    let mut rows = Vec::new();
    for ((key, label), setting) in
        CONTENT
            .into_iter()
            .zip([rule.javascript, rule.images, rule.popups])
    {
        let controls = permission_controls(look, cx, origin, Some(key), setting);
        rows.push(row(tk, medium, t(label), None, controls));
    }
    for (kind, key, label) in SitePermission::ALL {
        let setting = rule.permissions.get(&kind).copied();
        let controls = permission_controls(look, cx, origin, Some(key), setting);
        rows.push(row(tk, medium, t(label), None, controls));
    }
    let zoom = snap.preferences.web.site_zoom.get(origin).copied();
    rows.push(row(
        tk,
        medium,
        t("Site zoom"),
        None,
        zoom_controls(look, cx, origin, zoom),
    ));
    let clear = button(
        tk,
        medium,
        "clear-site-data",
        t("Clear data"),
        open_sheet(cx, format!("{CLEAR_SITE}{origin}")),
    );
    rows.push(row(
        tk,
        medium,
        t("Clear site data"),
        Some(t("Remove cookies and storage for this origin.").into()),
        vec![clear.into_any_element()],
    ));
    let forget = button(
        tk,
        medium,
        "site-forget",
        t("Reset choices"),
        open_sheet(cx, format!("{FORGET_SITE}{origin}")),
    );
    rows.push(row(
        tk,
        medium,
        t("Reset site choices"),
        None,
        vec![forget.into_any_element()],
    ));
    vec![
        group(
            tk,
            SharedString::from(origin.to_owned()),
            "",
            card(tk, rows),
        )
        .into_any_element(),
    ]
}

/// The question before a site's data or choices go, when it is the sheet open.
pub(super) fn sheet(
    open: &SharedString,
    look: &Look,
    cx: &Context<BrowserWindow>,
) -> Option<AnyElement> {
    if let Some(origin) = open.strip_prefix(CLEAR_SITE) {
        return Some(confirm_sheet(
            look,
            cx,
            ("clear-site-data", origin.to_owned()),
            ("Clear data", "Clear this site's cookies and storage?"),
        ));
    }
    let origin = open.strip_prefix(FORGET_SITE)?;
    Some(confirm_sheet(
        look,
        cx,
        ("site-forget", origin.to_owned()),
        ("Reset choices", "Remove the custom choices for this site?"),
    ))
}
