//! Settings > Sign-in, and Settings > Payment Methods and Addresses, in GPUI: filling and saving,
//! each saved sign-in, card or address with its buttons (a sign-in's password copied or shown, its
//! code copied), adding and editing one in a sheet, removing one behind a question, and the
//! breach check, import, export, passkeys and refreshing the list. Their rows, words and changes
//! are the page's (`pages/settings/autofill.rs`).

use design_tokens::row as spacing;
use gpui::{AnyElement, Context, SharedString, div, prelude::*};

use super::{
    Look,
    parts::{button, card, group, row},
    wire::{button_row, open_sheet, send, set, switch_row},
};
use crate::{
    locale::{phrase, t},
    pages::PageSnapshot,
    private_data::RecordKind,
    window::BrowserWindow,
};

/// The sheets: an entry of a kind added or edited, or removed, named `kind:id` after these.
const EDIT: &str = "private-edit:";
const REMOVE: &str = "private-remove:";

mod sheets;

pub(super) use sheets::sheet;

pub(super) fn kind_key(kind: RecordKind) -> &'static str {
    match kind {
        RecordKind::Login => "login",
        RecordKind::Card => "card",
        RecordKind::Address => "address",
        _ => "",
    }
}

fn kind_of(key: &str) -> Option<RecordKind> {
    match key {
        "login" => Some(RecordKind::Login),
        "card" => Some(RecordKind::Card),
        "address" => Some(RecordKind::Address),
        _ => None,
    }
}

/// A guest's page: nothing is saved there.
fn guest(look: &Look) -> Vec<AnyElement> {
    vec![
        card(
            look.tk,
            vec![row(
                look.tk,
                look.medium,
                t("Private browsing session"),
                Some(t("Saved entries are available in a regular profile.").into()),
                Vec::new(),
            )],
        )
        .into_any_element(),
    ]
}

/// A button at a card's end, on a row of its own.
fn at_end(control: impl IntoElement) -> AnyElement {
    div()
        .flex()
        .justify_end()
        .px(spacing::PAD_X)
        .py(spacing::PAD_Y)
        .child(control)
        .into_any_element()
}

fn refresh(look: &Look, cx: &Context<BrowserWindow>) -> AnyElement {
    button_row(
        look,
        "private-refresh",
        ("Update the list", None),
        "Refresh",
        set(cx, "private-refresh", "refresh"),
    )
}

pub(super) fn sign_in(
    snap: &PageSnapshot,
    look: &Look,
    cx: &Context<BrowserWindow>,
) -> Vec<AnyElement> {
    if snap.guest {
        return guest(look);
    }
    let (tk, medium) = (look.tk, look.medium);
    let fill = &snap.preferences.autofill;
    let never = fill.never_save.len();
    let offer: SharedString = match never {
        0 => t("Offer to save a sign-in an HTTPS page sends, and a strong password for a new one.").into(),
        1 => phrase("Offer to save a sign-in an HTTPS page sends, and a strong password for a new one. Never offered on {} site.", &[&never]).into(),
        _ => phrase("Offer to save a sign-in an HTTPS page sends, and a strong password for a new one. Never offered on {} sites.", &[&never]).into(),
    };
    let mut rows = vec![
        switch_row(
            look,
            cx,
            "fill-logins",
            (
                "Fill saved sign-ins",
                Some(t("Use Autofill from a site's page menu to fill a saved sign-in.").into()),
            ),
            fill.logins,
        ),
        switch_row(
            look,
            cx,
            "save-logins",
            ("Offer to save passwords", Some(offer)),
            fill.save_logins,
        ),
    ];
    let flagged = snap
        .private_rows
        .iter()
        .filter(|record| record.kind == RecordKind::Login && record.warning.is_some())
        .count();
    if flagged > 0 {
        let title = phrase(
            if flagged == 1 {
                "{} password to change"
            } else {
                "{} passwords to change"
            },
            &[&flagged],
        );
        rows.push(row(
            tk,
            medium,
            title,
            Some(
                t("Weak or reused, judged on this computer, or found in a breach when you check.")
                    .into(),
            ),
            Vec::new(),
        ));
    }
    rows.extend(entries(snap, RecordKind::Login, look, cx));
    rows.push(at_end(button(
        tk,
        medium,
        "private-add-login",
        t("Add a sign-in"),
        open_sheet(cx, format!("{EDIT}login:")),
    )));
    rows.push(button_row(
        look,
        "passwords-breaches",
        (
            "Check for breached passwords",
            Some(t("Sends only the first five characters of each password’s SHA-1 hash to Have I Been Pwned, through the profile’s proxy when it has one.").into()),
        ),
        "Check",
        set(cx, "passwords-breaches", "check"),
    ));
    rows.push(button_row(
        look,
        "passwords-import",
        (
            "Import passwords",
            Some(t("From a CSV file another browser or password manager exported. Sign-ins already saved are kept.").into()),
        ),
        "Import…",
        set(cx, "passwords-import", "import"),
    ));
    rows.push(button_row(
        look,
        "passwords-export",
        ("Export passwords", Some(t(export_note()).into())),
        "Export…",
        set(cx, "passwords-export", "export"),
    ));
    rows.push(row(
        tk,
        medium,
        t("Passkeys"),
        Some(t(passkeys_note()).into()),
        Vec::new(),
    ));
    rows.push(refresh(look, cx));
    vec![group(tk, t("Saved sign-ins"), t(saved_note()), card(tk, rows)).into_any_element()]
}

/// Which passkeys a site can use here, as the page says it.
fn passkeys_note() -> &'static str {
    if cfg!(target_os = "macos") && crate::app::passkeys::icloud_keychain() {
        "A site’s passkey can be made and used in iCloud Keychain, on a phone, or on a security key."
    } else if cfg!(target_os = "macos") {
        "On a phone (scan the code the site shows) or a security key. Passkeys in iCloud Keychain need a build signed with Apple’s browser passkey entitlement."
    } else if cfg!(target_os = "windows") {
        "With Windows Hello, on a phone, or on a security key."
    } else {
        "On a phone (scan the code the site shows) or a security key."
    }
}

/// What the export of passwords asks first, in the words of this system.
fn export_note() -> &'static str {
    if cfg!(target_os = "windows") {
        "To a CSV file other browsers import, after Windows Hello or your PIN. The file is not encrypted."
    } else if cfg!(target_os = "linux") {
        "To a CSV file other browsers import. Not available on Linux yet: Sid cannot check who is at the computer. The file is not encrypted."
    } else {
        "To a CSV file other browsers import, after Touch ID or your Mac password. The file is not encrypted."
    }
}

/// How saved passwords are guarded, in the words of this system.
fn saved_note() -> &'static str {
    if cfg!(target_os = "windows") {
        "Sign-ins are tied to an HTTPS site. Passwords are protected by your system’s credential store; showing, copying or exporting them asks for Windows Hello or your PIN."
    } else if cfg!(target_os = "linux") {
        "Sign-ins are tied to an HTTPS site. Passwords are protected by your system’s credential store. Showing, copying or exporting them is not available on Linux yet, because Sid cannot check who is at the computer."
    } else {
        "Sign-ins are tied to an HTTPS site. Passwords are protected by your system’s credential store; showing, copying or exporting them asks for Touch ID or your Mac password."
    }
}

pub(super) fn autofill(
    snap: &PageSnapshot,
    look: &Look,
    cx: &Context<BrowserWindow>,
) -> Vec<AnyElement> {
    if snap.guest {
        return guest(look);
    }
    let fill = &snap.preferences.autofill;
    let mut cards = Vec::new();
    for (kind, title, label, key, enabled, add) in [
        (
            RecordKind::Card,
            "Payment methods",
            "Fill payment methods",
            "fill-cards",
            fill.cards,
            "Add a card",
        ),
        (
            RecordKind::Address,
            "Addresses",
            "Fill addresses",
            "fill-addresses",
            fill.addresses,
            "Add an address",
        ),
    ] {
        let mut rows = vec![switch_row(
            look,
            cx,
            key,
            (
                label,
                Some(t("Choose an entry from Autofill in the page menu.").into()),
            ),
            enabled,
        )];
        rows.extend(entries(snap, kind, look, cx));
        rows.push(at_end(button(
            look.tk,
            look.medium,
            SharedString::from(format!("private-add-{}", kind_key(kind))),
            t(add),
            open_sheet(cx, format!("{EDIT}{}:", kind_key(kind))),
        )));
        cards.push(group(look.tk, t(title), "", card(look.tk, rows)).into_any_element());
    }
    cards.push(card(look.tk, vec![refresh(look, cx)]).into_any_element());
    cards
}

/// The saved entries of `kind`, each with what is said of it and its buttons.
fn entries(
    snap: &PageSnapshot,
    kind: RecordKind,
    look: &Look,
    cx: &Context<BrowserWindow>,
) -> Vec<AnyElement> {
    let (tk, medium) = (look.tk, look.medium);
    snap.private_rows
        .iter()
        .filter(|record| record.kind == kind)
        .enumerate()
        .map(|(index, record)| {
            let detail = [
                (!record.detail.is_empty()).then(|| record.detail.clone()),
                record
                    .warning
                    .as_ref()
                    .map(|warning| format!("⚠ {warning}")),
                record
                    .older_sync_version
                    .then(|| t("Older synced password").to_owned()),
            ]
            .into_iter()
            .flatten()
            .collect::<Vec<_>>()
            .join(" · ");
            let id = || vec![("id", SharedString::from(record.id.clone()))];
            let name =
                |what: &str| SharedString::from(format!("{what}-{}-{index}", kind_key(kind)));
            let mut controls = Vec::new();
            if kind == RecordKind::Login {
                controls.push(
                    button(
                        tk,
                        medium,
                        name("password-copy"),
                        t("Copy Password"),
                        send(cx, "password-copy", id()),
                    )
                    .into_any_element(),
                );
                controls.push(
                    button(
                        tk,
                        medium,
                        name("password-show"),
                        t("Show"),
                        send(cx, "password-show", id()),
                    )
                    .into_any_element(),
                );
                if record.code {
                    controls.push(
                        button(
                            tk,
                            medium,
                            name("password-code"),
                            t("Copy Code"),
                            send(cx, "password-code", id()),
                        )
                        .into_any_element(),
                    );
                }
            }
            let named = format!("{}:{}", kind_key(kind), record.id);
            controls.push(
                button(
                    tk,
                    medium,
                    name("private-edit"),
                    t("Edit"),
                    open_sheet(cx, format!("{EDIT}{named}")),
                )
                .into_any_element(),
            );
            controls.push(
                button(
                    tk,
                    medium,
                    name("private-remove"),
                    t("Remove"),
                    open_sheet(cx, format!("{REMOVE}{named}")),
                )
                .into_any_element(),
            );
            row(
                tk,
                medium,
                record.title.clone(),
                (!detail.is_empty()).then(|| detail.into()),
                controls,
            )
        })
        .collect()
}
