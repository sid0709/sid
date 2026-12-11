use crate::{
    locale::t,
    private_data::{RecordKind, Summary},
};

use super::{PageSnapshot, controls::*, esc};

pub(super) fn sign_in(snap: &PageSnapshot) -> String {
    if snap.guest {
        return guest();
    }
    let toggle = row(
        "Fill saved sign-ins",
        "Use Autofill from a site's page menu to fill a saved sign-in.",
        &switch(
            "fill-logins",
            "sign-in",
            "Fill saved sign-ins",
            snap.preferences.autofill.logins,
        ),
    );
    let never = snap.preferences.autofill.never_save.len();
    let offer = row(
        "Offer to save passwords",
        match never {
            0 => Text::Words(
                "Offer to save a sign-in an HTTPS page sends, and a strong password for a new one.",
            ),
            1 => phrase(
                "Offer to save a sign-in an HTTPS page sends, and a strong password for a new one. Never offered on {} site.",
                &[&never],
            ),
            _ => phrase(
                "Offer to save a sign-in an HTTPS page sends, and a strong password for a new one. Never offered on {} sites.",
                &[&never],
            ),
        },
        &switch(
            "save-logins",
            "sign-in",
            "Offer to save passwords",
            snap.preferences.autofill.save_logins,
        ),
    );
    let flagged = snap
        .private_rows
        .iter()
        .filter(|record| record.kind == RecordKind::Login && record.warning.is_some())
        .count();
    let health = if flagged == 0 {
        String::new()
    } else {
        row(
            phrase(
                if flagged == 1 {
                    "{} password to change"
                } else {
                    "{} passwords to change"
                },
                &[&flagged],
            ),
            "Weak or reused, judged on this computer, or found in a breach when you check.",
            "",
        )
    };
    let records = health + &entries(snap, RecordKind::Login, "sign-in");
    let editable = editor(RecordKind::Login, "sign-in", None, "Add a sign-in");
    let transfer = row(
        "Check for breached passwords",
        "Sends only the first five characters of each password’s SHA-1 hash to Have I Been Pwned, through the profile’s proxy when it has one.",
        &submit("passwords-breaches", "check", "sign-in", "Check"),
    ) + &row(
        "Import passwords",
        "From a CSV file another browser or password manager exported. Sign-ins already saved are kept.",
        &submit("passwords-import", "import", "sign-in", "Import…"),
    ) + &row(
        "Export passwords",
        export_note(),
        &submit("passwords-export", "export", "sign-in", "Export…"),
    );
    group(
        "Saved sign-ins",
        saved_sign_ins_note(),
        &(toggle + &offer + &records + &editable + &transfer + &passkeys() + &refresh("sign-in")),
    )
}

/// Which passkeys a site can use here. Chromium's own sheet asks for them, so this only says which
/// it offers: on a Mac, iCloud Keychain only in a build signed with Apple's browser passkey
/// entitlement (`docs/passkeys.md`), and a phone or a security key always.
fn passkeys() -> String {
    let detail = if cfg!(target_os = "macos") && crate::app::passkeys::icloud_keychain() {
        "A site’s passkey can be made and used in iCloud Keychain, on a phone, or on a security key."
    } else if cfg!(target_os = "macos") {
        "On a phone (scan the code the site shows) or a security key. Passkeys in iCloud Keychain need a build signed with Apple’s browser passkey entitlement."
    } else if cfg!(target_os = "windows") {
        "With Windows Hello, on a phone, or on a security key."
    } else {
        "On a phone (scan the code the site shows) or a security key."
    };
    row("Passkeys", detail, "")
}

/// What the export of passwords asks first, in the words of this system: Touch ID or the Mac
/// password, Windows Hello or a PIN. Linux has no such check, so it does not export.
fn export_note() -> &'static str {
    if cfg!(target_os = "windows") {
        "To a CSV file other browsers import, after Windows Hello or your PIN. The file is not encrypted."
    } else if cfg!(target_os = "linux") {
        "To a CSV file other browsers import. Not available on Linux yet: Sid cannot check who is at the computer. The file is not encrypted."
    } else {
        "To a CSV file other browsers import, after Touch ID or your Mac password. The file is not encrypted."
    }
}

/// How saved passwords are guarded, in the words of this system (see `export_note`).
fn saved_sign_ins_note() -> &'static str {
    if cfg!(target_os = "windows") {
        "Sign-ins are tied to an HTTPS site. Passwords are protected by your system’s credential store; showing, copying or exporting them asks for Windows Hello or your PIN."
    } else if cfg!(target_os = "linux") {
        "Sign-ins are tied to an HTTPS site. Passwords are protected by your system’s credential store. Showing, copying or exporting them is not available on Linux yet, because Sid cannot check who is at the computer."
    } else {
        "Sign-ins are tied to an HTTPS site. Passwords are protected by your system’s credential store; showing, copying or exporting them asks for Touch ID or your Mac password."
    }
}

pub(super) fn autofill(snap: &PageSnapshot) -> String {
    if snap.guest {
        return guest();
    }
    let fill = &snap.preferences.autofill;
    [
        autofill_group(
            snap,
            RecordKind::Card,
            "Payment methods",
            "Fill payment methods",
            "fill-cards",
            fill.cards,
        ),
        autofill_group(
            snap,
            RecordKind::Address,
            "Addresses",
            "Fill addresses",
            "fill-addresses",
            fill.addresses,
        ),
        card(&refresh("autofill")),
    ]
    .concat()
}

fn autofill_group(
    snap: &PageSnapshot,
    kind: RecordKind,
    title: &'static str,
    label: &'static str,
    key: &str,
    enabled: bool,
) -> String {
    let toggle = row(
        label,
        "Choose an entry from Autofill in the page menu.",
        &switch(key, "autofill", label, enabled),
    );
    let add = if kind == RecordKind::Card {
        "Add a card"
    } else {
        "Add an address"
    };
    group(
        title,
        "",
        &(toggle + &entries(snap, kind, "autofill") + &editor(kind, "autofill", None, add)),
    )
}

fn guest() -> String {
    card(&row(
        "Private browsing session",
        "Saved entries are available in a regular profile.",
        "",
    ))
}

fn refresh(back: &str) -> String {
    row(
        "Update the list",
        "",
        &submit("private-refresh", "refresh", back, "Refresh"),
    )
}

fn entries(snap: &PageSnapshot, kind: RecordKind, back: &str) -> String {
    snap.private_rows
        .iter()
        .filter(|record| record.kind == kind)
        .map(|record| {
            let remove = form(
                "private-delete",
                back,
                &(hidden("id", &record.id) + &hidden("kind", kind_key(kind))),
                "Remove",
            );
            let remove = disclosure("Remove", &remove);
            let detail = [
                (!record.detail.is_empty()).then(|| record.detail.clone()),
                record
                    .warning
                    .as_ref()
                    .map(|warning| format!("⚠ {warning}")),
                record
                    .older_sync_version
                    .then(|| crate::locale::t("Older synced password").to_owned()),
            ]
            .into_iter()
            .flatten()
            .collect::<Vec<_>>()
            .join(" · ");
            let reveal = if kind == RecordKind::Login {
                let id = hidden("id", &record.id);
                let code = if record.code {
                    form("password-code", back, &id, "Copy Code")
                } else {
                    String::new()
                };
                form("password-copy", back, &id, "Copy Password")
                    + &form("password-show", back, &id, "Show")
                    + &code
            } else {
                String::new()
            };
            row(
                &record.title,
                &detail,
                &(reveal + &editor(kind, back, Some(record), "Edit") + &remove),
            )
        })
        .collect()
}

fn editor(kind: RecordKind, back: &str, entry: Option<&Summary>, label: &'static str) -> String {
    let id = entry.map_or("", |entry| entry.id.as_str());
    let title = entry.map_or("", |entry| entry.title.as_str());
    let detail = entry.map_or("", |entry| entry.detail.as_str());
    let fields = match kind {
        RecordKind::Login => [
            input("origin", "Site", title, "https://example.com"),
            input("username", "Username", detail, "Username"),
            password("password", "Password"),
            optional_secret(
                "totp",
                "Verification code setup key (optional; empty removes it)",
            ),
        ]
        .concat(),
        RecordKind::Card => [
            input("name", "Name on card", "", "Name on card"),
            password("number", "Card number"),
            input("month", "Expiry month", "", "MM"),
            input("year", "Expiry year", "", "YYYY"),
        ]
        .concat(),
        RecordKind::Address => {
            let address = entry.and_then(|entry| entry.address.as_ref());
            [
                ("name", "Name", title),
                ("street", "Street and number", detail),
                (
                    "organization",
                    "Organization",
                    address.map_or("", |item| &item.organization),
                ),
                ("city", "City", address.map_or("", |item| &item.city)),
                (
                    "region",
                    "State or region",
                    address.map_or("", |item| &item.region),
                ),
                (
                    "postal",
                    "Postal code",
                    address.map_or("", |item| &item.postal),
                ),
                (
                    "country",
                    "Two-letter country code",
                    address.map_or("", |item| &item.country),
                ),
                ("tel", "Phone", address.map_or("", |item| &item.tel)),
                ("email", "Email", address.map_or("", |item| &item.email)),
            ]
            .into_iter()
            .map(|(key, label, value)| input(key, label, value, label))
            .collect()
        }
        _ => return String::new(),
    };
    let action = format!("sid://settings/apply/private-save?back={back}");
    let form = format!(
        r#"<form class="form-controls" autocomplete="off" method="post" action="{action}"><!--sid-form-token-->{}{}{fields}<button class="button" type="submit">{}</button></form>"#,
        hidden("kind", kind_key(kind)),
        hidden("id", id),
        esc(t("Save")),
    );
    disclosure(label, &form)
}

/// A secret field that may stay empty; saving with it empty removes what it held.
fn optional_secret(name: &str, label: &'static str) -> String {
    let label = t(label);
    format!(
        r#"<input class="field" type="password" maxlength="1000" name="{name}" aria-label="{label}" placeholder="{label}" autocomplete="off">"#
    )
}

fn password(name: &str, label: &'static str) -> String {
    let label = t(label);
    format!(
        r#"<input class="field" type="password" maxlength="1000" name="{name}" aria-label="{label}" placeholder="{label}" autocomplete="off" required>"#
    )
}

fn disclosure(label: &'static str, control: &str) -> String {
    format!(
        r#"<details class="confirm"><summary class="button">{}</summary><div>{control}</div></details>"#,
        esc(t(label))
    )
}

fn kind_key(kind: RecordKind) -> &'static str {
    match kind {
        RecordKind::Login => "login",
        RecordKind::Card => "card",
        RecordKind::Address => "address",
        _ => "",
    }
}
