//! Sid Account's offer to sign in before an account is signed in, and the sheets its flows open:
//! the password changed, the account deleted with its password or a provider, unlocking with the
//! recovery key or the password, and starting over.

use design_ui::{Labeled, Value};
use gpui::{AnyElement, Context, SharedString, prelude::*, px};

use super::{
    super::{
        Look,
        forms::{primary_button, sheet as sheet_over},
        parts::{button, card, link_row, plain, row},
        wire::{close_sheet, confirm_sheet, form_field, send, send_form, set},
    },
    flows::{
        CHANGE_PASSWORD, DELETE_WITH_PASSWORD, END_TO_END_OFF, END_TO_END_ON, PROVIDER_DELETE,
        START_OVER, UNLOCK_PASSWORD, UNLOCK_RECOVERY, action, provider_named, words,
    },
};
use crate::{
    app::account::server_address,
    locale::t,
    pages::PageSnapshot,
    services::sign_in::Provider,
    window::{BrowserWindow, SettingsForm},
};

/// Before a sign-in, as Chrome's "You and Google": the offer to sign in with each provider this
/// copy of Sid offers, and the profile's own rows.
pub(super) fn signed_out(
    snap: &PageSnapshot,
    look: &Look,
    cx: &Context<BrowserWindow>,
) -> AnyElement {
    let (tk, medium) = (look.tk, look.medium);
    let saved = snap.preferences.account.server.as_str();
    let server = if saved.is_empty() {
        option_env!("SID_SERVER_URL").unwrap_or_default()
    } else {
        saved
    };
    let offered = Provider::offered();
    let mut controls: Vec<AnyElement> = Vec::new();
    if offered.is_empty() {
        controls.push(
            Value::new(
                plain(tk),
                t("This copy of Sid was built without Google sign-in."),
            )
            .into_any_element(),
        );
    }
    for (at, provider) in offered.iter().enumerate() {
        let label = t(match provider {
            Provider::Google => "Continue with Google",
            Provider::Microsoft => "Continue with Microsoft",
        });
        let key = action(*provider, "");
        // A known server goes along unseen; another is typed here first.
        let press = if server_address(server).is_some() {
            send(cx, key, vec![("server", server.to_owned().into())])
        } else {
            let form = SettingsForm {
                id: SharedString::from(format!("{key}-server")),
                key,
                fixed: Vec::new(),
                fields: vec![("server", server.to_owned().into())],
            };
            controls.push(form_field(
                look,
                cx,
                &form,
                ("server", "https://", px(200.)),
            ));
            send_form(cx, &form)
        };
        let id = SharedString::from(format!("{key}-send"));
        controls.push(if at == 0 {
            primary_button(tk, medium, id, label, press).into_any_element()
        } else {
            button(tk, medium, id, label, press).into_any_element()
        });
    }
    let mut rows = vec![row(
        tk,
        medium,
        t("Make Sid your own"),
        Some(
            t("To get your passwords, bookmarks, and more on all your devices, sign in to Sid")
                .into(),
        ),
        controls,
    )];
    if let Some(id) = snap.profile_id {
        rows.push(link_row(
            tk,
            medium,
            "account-customize-profile",
            (t("Customize profile").into(), None),
            None,
            set(cx, "profile-edit", id.to_string()),
        ));
    }
    rows.push(link_row(
        tk,
        medium,
        "account-import",
        (t("Import bookmarks and settings").into(), None),
        None,
        set(cx, "import-profile", "open"),
    ));
    card(tk, rows).into_any_element()
}

/// A sheet with one form of masked fields, each with its name over it, and the button that sends it.
fn secret_sheet(
    look: &Look,
    cx: &Context<BrowserWindow>,
    (title, line): (&'static str, Option<&'static str>),
    form: SettingsForm,
    fields: &[(&'static str, &'static str)],
) -> AnyElement {
    let (tk, medium) = (look.tk, look.medium);
    let body = fields
        .iter()
        .map(|&(name, label)| {
            Labeled::new(
                plain(tk),
                t(label),
                form_field(look, cx, &form, (name, t(label), px(384.))),
            )
            .into_any_element()
        })
        .collect();
    let send_label = if title.starts_with("Unlock") {
        "Unlock"
    } else {
        title
    };
    let actions = vec![
        button(tk, medium, "sheet-cancel", t("Cancel"), close_sheet(cx)).into_any_element(),
        primary_button(
            tk,
            medium,
            "sheet-confirm",
            t(send_label),
            send_form(cx, &form),
        )
        .into_any_element(),
    ];
    sheet_over(
        tk,
        (t(title).into(), line.map(|line| t(line).into())),
        body,
        actions,
    )
    .into_any_element()
}

/// A form sent as `key` with `fixed`, and these fields typed.
fn form_of(
    key: &'static str,
    fixed: Vec<(&'static str, SharedString)>,
    fields: &[&'static str],
) -> SettingsForm {
    SettingsForm {
        id: key.into(),
        key,
        fixed,
        fields: fields
            .iter()
            .map(|name| (*name, SharedString::default()))
            .collect(),
    }
}

/// The sheet of the account's flows that is open, if one is.
pub(super) fn sheet(
    open: &SharedString,
    _: &PageSnapshot,
    look: &Look,
    cx: &Context<BrowserWindow>,
) -> Option<AnyElement> {
    match open.as_ref() {
        CHANGE_PASSWORD => {
            return Some(secret_sheet(
                look,
                cx,
                (
                    "Change password",
                    Some("Choose a new password for your Sid account."),
                ),
                form_of(
                    "account-change-password",
                    Vec::new(),
                    &["password", "new-password"],
                ),
                &[
                    ("password", "Current password"),
                    ("new-password", "New password"),
                ],
            ));
        }
        DELETE_WITH_PASSWORD => {
            return Some(secret_sheet(
                look,
                cx,
                (
                    "Delete account",
                    Some(
                        "This permanently deletes your account and its synced data from the server.",
                    ),
                ),
                form_of(
                    "account-delete",
                    vec![("value", "confirm".into())],
                    &["password"],
                ),
                &[("password", "Password")],
            ));
        }
        UNLOCK_RECOVERY => {
            return Some(secret_sheet(
                look,
                cx,
                ("Unlock with recovery key", None),
                form_of("account-pending-recovery", Vec::new(), &["recovery"]),
                &[("recovery", "Recovery key")],
            ));
        }
        UNLOCK_PASSWORD => {
            return Some(secret_sheet(
                look,
                cx,
                ("Unlock with password", None),
                form_of("account-pending-password", Vec::new(), &["password"]),
                &[("password", "Password")],
            ));
        }
        _ => {}
    }
    if open.as_ref() == END_TO_END_OFF {
        return Some(confirm_sheet(
            look,
            cx,
            ("account-end-to-end-off", "confirm"),
            (
                "Turn off end-to-end encryption",
                "Sid will keep an encrypted copy of your key, so a new device only needs your sign-in. Sid, or someone who gets into your account, could then read what you sync.",
            ),
        ));
    }
    if let Some(provider) = open.strip_prefix(END_TO_END_ON).and_then(provider_named) {
        return Some(confirm_sheet(
            look,
            cx,
            (action(provider, "-e2ee"), "confirm"),
            ("Turn on end-to-end encryption", words(provider).end_to_end),
        ));
    }
    if let Some(provider) = open.strip_prefix(START_OVER).and_then(provider_named) {
        return Some(confirm_sheet(
            look,
            cx,
            (action(provider, "-start-over"), "confirm"),
            ("Start over", words(provider).start_over),
        ));
    }
    let provider = open
        .strip_prefix(PROVIDER_DELETE)
        .and_then(provider_named)?;
    Some(confirm_sheet(
        look,
        cx,
        (action(provider, "-delete"), "confirm"),
        ("Delete account", words(provider).delete),
    ))
}
