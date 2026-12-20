//! The sheets of Sign-in and of Payment Methods and Addresses: an entry added or edited, with the
//! fields its kind takes, and an entry removed behind a question.

use design_ui::Labeled;
use gpui::{AnyElement, ClickEvent, Context, SharedString, prelude::*, px};

use super::{
    super::{
        Look,
        forms::{primary_button, sheet as sheet_over},
        parts::{button, plain},
        wire::{close_sheet, form_field, send_form},
    },
    EDIT, REMOVE, kind_of,
};
use crate::{
    locale::t,
    pages::PageSnapshot,
    private_data::{RecordKind, Summary},
    window::{BrowserWindow, SettingsForm},
};

/// The sheet open over Sign-in or Payment Methods and Addresses, if one is.
pub(in super::super) fn sheet(
    snap: &PageSnapshot,
    look: &Look,
    cx: &Context<BrowserWindow>,
) -> Option<AnyElement> {
    let open = look.browser.settings_sheet.clone()?;
    let (removing, named) = match (open.strip_prefix(REMOVE), open.strip_prefix(EDIT)) {
        (Some(named), _) => (true, named),
        (_, Some(named)) => (false, named),
        _ => return None,
    };
    let (key, id) = named.split_once(':')?;
    let kind = kind_of(key)?;
    let entry = snap
        .private_rows
        .iter()
        .find(|record| record.kind == kind && record.id == id);
    let (tk, medium) = (look.tk, look.medium);
    if removing {
        let entry = entry?;
        let fields = [
            ("id", SharedString::from(id.to_owned())),
            ("kind", SharedString::from(key.to_owned())),
        ];
        let remove = cx.listener(move |view, _: &ClickEvent, window, cx| {
            let sent: Vec<(&str, &str)> = fields
                .iter()
                .map(|(name, value)| (*name, value.as_ref()))
                .collect();
            if view.change_setting_form("private-delete", &sent, window, cx) {
                view.close_settings_sheet(window, cx);
            }
        });
        let actions = vec![
            button(tk, medium, "sheet-cancel", t("Cancel"), close_sheet(cx)).into_any_element(),
            primary_button(tk, medium, "sheet-confirm", t("Remove"), remove).into_any_element(),
        ];
        return Some(
            sheet_over(
                tk,
                (t("Remove").into(), Some(entry.title.clone().into())),
                Vec::new(),
                actions,
            )
            .into_any_element(),
        );
    }
    Some(editor(kind, key, entry, look, cx))
}

/// The sheet that adds an entry of `kind`, or edits `entry`.
fn editor(
    kind: RecordKind,
    key: &str,
    entry: Option<&Summary>,
    look: &Look,
    cx: &Context<BrowserWindow>,
) -> AnyElement {
    let (tk, medium) = (look.tk, look.medium);
    let title = entry.map_or("", |entry| entry.title.as_str());
    let detail = entry.map_or("", |entry| entry.detail.as_str());
    let address = entry.and_then(|entry| entry.address.as_ref());
    let held = |value: &str| SharedString::from(value.to_owned());
    // Each field: its name in the form, its label, and what it holds.
    let fields: Vec<(&'static str, &'static str, SharedString)> = match kind {
        RecordKind::Login => vec![
            ("origin", "Site", held(title)),
            ("username", "Username", held(detail)),
            ("password", "Password", SharedString::default()),
            (
                "totp",
                "Verification code setup key (optional; empty removes it)",
                SharedString::default(),
            ),
        ],
        RecordKind::Card => vec![
            ("name", "Name on card", SharedString::default()),
            ("number", "Card number", SharedString::default()),
            ("month", "Expiry month", SharedString::default()),
            ("year", "Expiry year", SharedString::default()),
        ],
        _ => vec![
            ("name", "Name", held(title)),
            ("street", "Street and number", held(detail)),
            (
                "organization",
                "Organization",
                held(address.map_or("", |item| &item.organization)),
            ),
            ("city", "City", held(address.map_or("", |item| &item.city))),
            (
                "region",
                "State or region",
                held(address.map_or("", |item| &item.region)),
            ),
            (
                "postal",
                "Postal code",
                held(address.map_or("", |item| &item.postal)),
            ),
            (
                "country",
                "Two-letter country code",
                held(address.map_or("", |item| &item.country)),
            ),
            ("tel", "Phone", held(address.map_or("", |item| &item.tel))),
            (
                "email",
                "Email",
                held(address.map_or("", |item| &item.email)),
            ),
        ],
    };
    let id = entry.map_or(String::new(), |entry| entry.id.clone());
    let form = SettingsForm {
        id: SharedString::from(format!("private-save:{key}:{id}")),
        key: "private-save",
        fixed: vec![
            ("kind", SharedString::from(key.to_owned())),
            ("id", id.into()),
        ],
        fields: fields
            .iter()
            .map(|(name, _, value)| (*name, value.clone()))
            .collect(),
    };
    let body = fields
        .iter()
        .map(|&(name, label, _)| {
            let placeholder = match name {
                "origin" => "https://example.com",
                "month" => "MM",
                "year" => "YYYY",
                _ => "",
            };
            Labeled::new(
                plain(tk),
                t(label),
                form_field(look, cx, &form, (name, placeholder, px(384.))),
            )
            .into_any_element()
        })
        .collect();
    let heading = match (kind, entry.is_some()) {
        (_, true) => "Edit",
        (RecordKind::Login, false) => "Add a sign-in",
        (RecordKind::Card, false) => "Add a card",
        _ => "Add an address",
    };
    let actions = vec![
        button(tk, medium, "sheet-cancel", t("Cancel"), close_sheet(cx)).into_any_element(),
        primary_button(tk, medium, "sheet-save", t("Save"), send_form(cx, &form))
            .into_any_element(),
    ];
    sheet_over(tk, (t(heading).into(), None), body, actions).into_any_element()
}
