//! Settings > Key Vault in GPUI: the person's keys, which the agent uses without ever reading
//! them. A key is added in a sheet (its name, kind, sites, when it is asked about, and its values,
//! typed masked and never shown again), and each key is edited (its sites and asking) or deleted
//! behind a question. Its rows, words and changes are the page's (`pages/settings/keys.rs`).

use design_ui::Labeled;
use gpui::{AnyElement, Context, SharedString, prelude::*, px};
use sid_harness::keys::{self, KeyAsk, KeyEntry, KeyKind};

use super::{
    Look,
    forms::{primary_button, sheet as sheet_over},
    parts::{button, card, group, plain, row},
    wire::{close_sheet, confirm_sheet, form_field, open_sheet, pick_menu, send_form},
};
use crate::{
    locale::{phrase, t},
    pages::PageSnapshot,
    window::{BrowserWindow, SettingsForm},
};

const KINDS: [(&str, &str); 4] = [
    ("card", "Payment card"),
    ("token", "API key"),
    ("number", "Identity or account number"),
    ("text", "Other secret"),
];
const ASKS: [(&str, &str); 4] = [
    ("", "As its kind does"),
    ("every_time", "Ask me each time"),
    ("once_per_task", "Ask me once a task"),
    ("never", "Don't ask on its sites"),
];
/// The sheets: adding a key, and editing or deleting the key named after these.
const ADD: &str = "key-add";
const EDIT: &str = "key-edit:";
const DELETE: &str = "key-delete:";

pub(super) fn render(
    snap: &PageSnapshot,
    look: &Look,
    cx: &Context<BrowserWindow>,
) -> Vec<AnyElement> {
    let (tk, medium) = (look.tk, look.medium);
    let Some(folder) = snap.folder.as_ref().filter(|_| !snap.guest) else {
        return vec![
            card(
                tk,
                vec![row(
                    tk,
                    medium,
                    t("Key Vault"),
                    Some(t("The Key Vault belongs to regular profiles.").into()),
                    Vec::new(),
                )],
            )
            .into_any_element(),
        ];
    };
    let kept = keys::load(folder);
    let add = button(tk, medium, "key-add", t("Add"), open_sheet(cx, ADD));
    let mut groups = vec![
        group(
            tk,
            t("Key Vault"),
            t("Values Sid uses for you without ever reading them: each key is a tool of the agent's, typed into a page only on the sites you name, and asked about as you choose. The values stay in this computer's keychain and are never shown here."),
            card(
                tk,
                vec![row(
                    tk,
                    medium,
                    t("Add a key"),
                    Some(t("A card's number, expiry, code and name, or one value for any other kind. Fill in the values its kind takes.").into()),
                    vec![add.into_any_element()],
                )],
            ),
        )
        .into_any_element(),
    ];
    if !kept.entries.is_empty() {
        let rows = kept
            .entries
            .iter()
            .enumerate()
            .map(|(index, entry)| key_row(index, entry, look, cx))
            .collect();
        groups.push(group(tk, t("Keys"), "", card(tk, rows)).into_any_element());
    }
    groups
}

/// What a key is, where it is used, when it is asked about, and how often it was used.
fn key_detail(entry: &KeyEntry) -> String {
    let kind = match entry.kind {
        KeyKind::Card => t("Payment card"),
        KeyKind::Token => t("API key"),
        KeyKind::Number => t("Identity or account number"),
        KeyKind::Text => t("Other secret"),
    };
    let sites = if entry.sites.is_empty() {
        t("Any https page").to_owned()
    } else {
        phrase("On {}", &[&entry.sites.join(", ")])
    };
    let ask = match entry.asks() {
        KeyAsk::EveryTime => t("Asked each time"),
        KeyAsk::OncePerTask => t("Asked once a task"),
        KeyAsk::Never => t("Not asked on its sites"),
    };
    let mut parts = vec![kind.to_owned(), sites, ask.to_owned()];
    if entry.uses > 0 {
        parts.push(phrase("Used {} times", &[&entry.uses]));
    }
    parts.join(" · ")
}

fn key_row(index: usize, entry: &KeyEntry, look: &Look, cx: &Context<BrowserWindow>) -> AnyElement {
    let (tk, medium) = (look.tk, look.medium);
    let controls = vec![
        button(
            tk,
            medium,
            ("key-edit", index),
            t("Edit"),
            open_sheet(cx, format!("{EDIT}{}", entry.name)),
        )
        .into_any_element(),
        button(
            tk,
            medium,
            ("key-delete", index),
            t("Delete"),
            open_sheet(cx, format!("{DELETE}{}", entry.name)),
        )
        .into_any_element(),
    ];
    row(
        tk,
        medium,
        entry.label.clone(),
        Some(key_detail(entry).into()),
        controls,
    )
}

/// The sheet open over the Key Vault, if one is.
pub(super) fn sheet(
    snap: &PageSnapshot,
    look: &Look,
    cx: &Context<BrowserWindow>,
) -> Option<AnyElement> {
    let open = look.browser.settings_sheet.clone()?;
    if open.as_ref() == ADD {
        return Some(add_sheet(look, cx));
    }
    if let Some(name) = open.strip_prefix(DELETE) {
        return Some(confirm_sheet(
            look,
            cx,
            ("key-delete", name.to_owned()),
            ("Delete", "Delete this key and its values?"),
        ));
    }
    let name = open.strip_prefix(EDIT)?;
    let folder = snap.folder.as_ref()?;
    let kept = keys::load(folder);
    let entry = kept.entries.iter().find(|entry| entry.name == name)?;
    Some(edit_sheet(entry, look, cx))
}

/// A field of a sheet, `wide`, with its name over it.
fn labeled(
    look: &Look,
    cx: &Context<BrowserWindow>,
    form: &SettingsForm,
    (name, label, placeholder): (&'static str, &'static str, &'static str),
) -> AnyElement {
    Labeled::new(
        plain(look.tk),
        t(label),
        form_field(look, cx, form, (name, placeholder, px(384.))),
    )
    .into_any_element()
}

/// The sheet that adds a key: its name, kind, sites and asking, and the values its kind takes.
fn add_sheet(look: &Look, cx: &Context<BrowserWindow>) -> AnyElement {
    let (tk, medium) = (look.tk, look.medium);
    let picks = &look.browser.settings_fields;
    let kind = picks
        .pick(ADD, "kind")
        .cloned()
        .unwrap_or_else(|| "card".into());
    let ask = picks.pick(ADD, "ask").cloned().unwrap_or_default();
    let form = SettingsForm {
        id: ADD.into(),
        key: "key-add",
        fixed: vec![("kind", kind.clone()), ("ask", ask.clone())],
        fields: [
            "label", "sites", "value", "number", "expiry", "cvc", "holder",
        ]
        .into_iter()
        .map(|name| (name, SharedString::default()))
        .collect(),
    };
    let kinds = pick_menu(
        look,
        cx,
        (ADD.into(), "kind", "key-add-kind".into()),
        &KINDS,
        &kind,
    );
    let asks = pick_menu(
        look,
        cx,
        (ADD.into(), "ask", "key-add-ask".into()),
        &ASKS,
        &ask,
    );
    let body = vec![
        labeled(look, cx, &form, ("label", "Name", "Personal Visa")),
        Labeled::new(plain(tk), t("Kind"), kinds).into_any_element(),
        labeled(
            look,
            cx,
            &form,
            ("sites", "Sites", "shop.example, pay.example"),
        ),
        Labeled::new(plain(tk), t("When to ask"), asks).into_any_element(),
        labeled(
            look,
            cx,
            &form,
            ("value", "Value (an API key, a number or a text)", ""),
        ),
        labeled(look, cx, &form, ("number", "Card number", "")),
        labeled(look, cx, &form, ("expiry", "Expiry (MM/YY)", "")),
        labeled(look, cx, &form, ("cvc", "Security code", "")),
        labeled(look, cx, &form, ("holder", "Name on the card", "")),
    ];
    let actions = vec![
        button(tk, medium, "sheet-cancel", t("Cancel"), close_sheet(cx)).into_any_element(),
        primary_button(tk, medium, "sheet-save", t("Add"), send_form(cx, &form)).into_any_element(),
    ];
    sheet_over(tk, (t("Add a key").into(), None), body, actions).into_any_element()
}

/// The sheet that changes where a key is used and when it is asked about.
fn edit_sheet(entry: &KeyEntry, look: &Look, cx: &Context<BrowserWindow>) -> AnyElement {
    let (tk, medium) = (look.tk, look.medium);
    let id = format!("key-use:{}", entry.name);
    let ask = look
        .browser
        .settings_fields
        .pick(&id, "ask")
        .cloned()
        .unwrap_or_else(|| entry.ask.name().into());
    let form = SettingsForm {
        id: id.clone().into(),
        key: "key-use",
        fixed: vec![("name", entry.name.clone().into()), ("ask", ask.clone())],
        fields: vec![("sites", entry.sites.join(", ").into())],
    };
    let asks = pick_menu(
        look,
        cx,
        (id.clone().into(), "ask", format!("{id}-ask").into()),
        &ASKS[1..],
        &ask,
    );
    let body = vec![
        labeled(
            look,
            cx,
            &form,
            ("sites", "Sites", "shop.example, pay.example"),
        ),
        Labeled::new(plain(tk), t("When to ask"), asks).into_any_element(),
    ];
    let actions = vec![
        button(tk, medium, "sheet-cancel", t("Cancel"), close_sheet(cx)).into_any_element(),
        primary_button(tk, medium, "sheet-save", t("Save"), send_form(cx, &form))
            .into_any_element(),
    ];
    sheet_over(
        tk,
        (
            t("Where the key is used").into(),
            Some(t("With no site named, the key may be used on any https page, and you are asked each time.").into()),
        ),
        body,
        actions,
    )
    .into_any_element()
}
