//! Sid Account's flows with Google or Microsoft (`sid-server/docs/federated-sign-in.md`): making
//! the account, finishing a sign-in on this computer, other devices asking this one for the key, a
//! deletion asked for on the website, the providers of a signed-in account, and the offer to sign
//! in; and the sheets they open.

use design_tokens::row as spacing;
use design_ui::Value;
use gpui::{AnyElement, Context, SharedString, div, prelude::*, px};

use super::super::{
    Look,
    days::device_time,
    parts::{button, card, group, plain, row},
    wire::{form_field, open_sheet, send_form, set},
};
use crate::{
    app::account::{JoinStatus, PendingView, SignupView, View},
    locale::{phrase, t},
    services::sign_in::Provider,
    window::{BrowserWindow, SettingsForm},
};

/// The sheets: the password changed, the account deleted with its password, unlocking with the
/// recovery key or the password, and starting over or deleting with a provider named after these.
pub(super) const CHANGE_PASSWORD: &str = "account-change-password";
pub(super) const DELETE_WITH_PASSWORD: &str = "account-delete";
pub(super) const UNLOCK_RECOVERY: &str = "account-pending-recovery";
pub(super) const UNLOCK_PASSWORD: &str = "account-pending-password";
pub(super) const START_OVER: &str = "account-start-over:";
pub(super) const PROVIDER_DELETE: &str = "account-provider-delete:";
/// The questions before end-to-end encryption goes on (with the provider to sign in with) and off.
pub(super) const END_TO_END_ON: &str = "account-end-to-end-on:";
pub(super) const END_TO_END_OFF: &str = "account-end-to-end-off";

/// What the pages say of one provider.
pub(super) struct Words {
    pub(super) name: &'static str,
    pub(super) no_account: &'static str,
    pub(super) signed_in_as: &'static str,
    pub(super) signed_in: &'static str,
    pub(super) start_over: &'static str,
    pub(super) signs_in: &'static str,
    pub(super) also: &'static str,
    pub(super) link: &'static str,
    pub(super) delete: &'static str,
    pub(super) end_to_end: &'static str,
}

pub(super) fn words(provider: Provider) -> Words {
    match provider {
        Provider::Google => Words {
            name: "Google sign-in",
            no_account: "No Sid account uses this Google account yet.",
            signed_in_as: "Signed in with Google as {}.",
            signed_in: "Signed in with Google.",
            start_over: "This makes new keys and erases everything synced to this account. Your other devices are signed out. Sid asks you to sign in with Google again first.",
            signs_in: "This account signs in with Google.",
            also: "Also sign in to this account with your Google account.",
            link: "Link Google account",
            delete: "This permanently deletes your account and its synced data from the server. Sid asks you to sign in with Google again to confirm.",
            end_to_end: "New devices will need approval from a signed-in device, or your recovery key, and Sid deletes its copy of your key. If you lose every device and the recovery key, your synced data cannot be recovered. Sid asks you to sign in with Google again, then shows a new recovery key to keep.",
        },
        Provider::Microsoft => Words {
            name: "Microsoft sign-in",
            no_account: "No Sid account uses this Microsoft account yet.",
            signed_in_as: "Signed in with Microsoft as {}.",
            signed_in: "Signed in with Microsoft.",
            start_over: "This makes new keys and erases everything synced to this account. Your other devices are signed out. Sid asks you to sign in with Microsoft again first.",
            signs_in: "This account signs in with Microsoft.",
            also: "Also sign in to this account with your Microsoft account.",
            link: "Link Microsoft account",
            delete: "This permanently deletes your account and its synced data from the server. Sid asks you to sign in with Microsoft again to confirm.",
            end_to_end: "New devices will need approval from a signed-in device, or your recovery key, and Sid deletes its copy of your key. If you lose every device and the recovery key, your synced data cannot be recovered. Sid asks you to sign in with Microsoft again, then shows a new recovery key to keep.",
        },
    }
}

/// A provider's actions, as the page names them (`account-google-link`, ...).
pub(super) fn action(provider: Provider, what: &str) -> &'static str {
    match (provider, what) {
        (Provider::Google, "") => "account-google",
        (Provider::Google, "-link") => "account-google-link",
        (Provider::Google, "-delete") => "account-google-delete",
        (Provider::Google, "-e2ee") => "account-google-e2ee",
        (Provider::Google, _) => "account-google-start-over",
        (Provider::Microsoft, "") => "account-microsoft",
        (Provider::Microsoft, "-link") => "account-microsoft-link",
        (Provider::Microsoft, "-delete") => "account-microsoft-delete",
        (Provider::Microsoft, "-e2ee") => "account-microsoft-e2ee",
        (Provider::Microsoft, _) => "account-microsoft-start-over",
    }
}

pub(super) fn provider_named(name: &str) -> Option<Provider> {
    Provider::ALL
        .into_iter()
        .find(|provider| provider.name() == name)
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

/// Six digits as two groups of three, the way both devices show them.
fn spaced(code: &str) -> String {
    if code.len() == 6 && code.is_ascii() {
        format!("{} {}", &code[..3], &code[3..])
    } else {
        code.to_owned()
    }
}

/// The sign-up offered for a provider's account that has no Sid account yet.
pub(super) fn signup(view: &SignupView, look: &Look, cx: &Context<BrowserWindow>) -> AnyElement {
    let (tk, medium) = (look.tk, look.medium);
    let line: SharedString = match view.email.as_deref() {
        Some(email) => phrase("No Sid account uses {} yet.", &[&email]).into(),
        None => t(words(view.provider).no_account).into(),
    };
    let form = SettingsForm {
        id: "account-google-create".into(),
        key: "account-google-create",
        fixed: vec![("value", "confirm".into())],
        fields: vec![("invite", SharedString::default())],
    };
    let controls = vec![
        form_field(
            look,
            cx,
            &form,
            (
                "invite",
                t("Invite code (only if the server asks for one)"),
                px(220.),
            ),
        ),
        button(
            tk,
            medium,
            "account-google-create-send",
            t("Create account"),
            send_form(cx, &form),
        )
        .into_any_element(),
        button(
            tk,
            medium,
            "account-google-cancel",
            t("Cancel"),
            set(cx, "account-google-cancel", "confirm"),
        )
        .into_any_element(),
    ];
    let rows = vec![row(
        tk,
        medium,
        t("This computer makes your account’s keys"),
        Some(t("Your synced data is encrypted with keys only your devices hold. Sid shows a recovery key once: keep it, it is the way back if you lose every device.").into()),
        controls,
    )];
    group(tk, t("Create your Sid account"), line, card(tk, rows)).into_any_element()
}

/// This computer waiting for the account's key from another device, or unlocking it otherwise.
pub(super) fn pending(
    view: &PendingView,
    password: bool,
    look: &Look,
    cx: &Context<BrowserWindow>,
) -> AnyElement {
    let (tk, medium) = (look.tk, look.medium);
    let again = || {
        vec![
            button(
                tk,
                medium,
                "account-join-again",
                t("Ask again"),
                set(cx, "account-join-again", "ask"),
            )
            .into_any_element(),
        ]
    };
    let status = match view.status {
        JoinStatus::Waiting => row(
            tk,
            medium,
            t("Approve this computer on one of your devices"),
            Some(t("Open Sid on a device that is signed in. A request appears there; open it to see a code.").into()),
            Vec::new(),
        ),
        JoinStatus::Showing => row(
            tk,
            medium,
            phrase("Code: {}", &[&spaced(view.code.as_deref().unwrap_or_default())]),
            Some(t("Check that your other device shows the same code, then approve there.").into()),
            Vec::new(),
        ),
        JoinStatus::Denied => row(tk, medium, t("The request was denied."), None, again()),
        JoinStatus::Expired => row(tk, medium, t("The request ran out."), None, again()),
        JoinStatus::Unreachable => row(tk, medium, t("Sid couldn’t reach the account server."), None, again()),
    };
    let mut rows = vec![status];
    if view.recovery {
        rows.push(row(
            tk,
            medium,
            t("Use your recovery key instead"),
            None,
            vec![
                button(
                    tk,
                    medium,
                    "account-unlock-recovery",
                    t("Unlock with recovery key"),
                    open_sheet(cx, UNLOCK_RECOVERY),
                )
                .into_any_element(),
            ],
        ));
    }
    if view.password {
        rows.push(row(
            tk,
            medium,
            t("Use your password instead"),
            None,
            vec![
                button(
                    tk,
                    medium,
                    "account-unlock-password",
                    t("Unlock with password"),
                    open_sheet(cx, UNLOCK_PASSWORD),
                )
                .into_any_element(),
            ],
        ));
    }
    if !password && !view.password {
        rows.push(row(
            tk,
            medium,
            t("Lost every device and the recovery key?"),
            None,
            vec![
                button(
                    tk,
                    medium,
                    "account-start-over",
                    t("Start over"),
                    open_sheet(cx, format!("{START_OVER}{}", view.provider.name())),
                )
                .into_any_element(),
            ],
        ));
    }
    rows.push(at_end(button(
        tk,
        medium,
        "account-cancel-sign-in",
        t("Cancel sign-in"),
        set(cx, "account-google-cancel", "confirm"),
    )));
    let said = words(view.provider);
    let line: SharedString = match view.email.as_deref() {
        Some(email) => phrase(said.signed_in_as, &[&email]).into(),
        None => t(said.signed_in).into(),
    };
    group(tk, t("Finish signing in"), line, card(tk, rows)).into_any_element()
}

/// Other devices asking this one for the account's key, on the signed-in page.
pub(super) fn requests(
    view: &View,
    look: &Look,
    cx: &Context<BrowserWindow>,
) -> Option<AnyElement> {
    if view.join_requests.is_empty() {
        return None;
    }
    let (tk, medium) = (look.tk, look.medium);
    let rows = view
        .join_requests
        .iter()
        .enumerate()
        .map(|(index, request)| {
            let detail = phrase(
                "{} · asked {}",
                &[&request.platform, &device_time(request.created_at)],
            );
            let shown = view
                .approval
                .as_ref()
                .is_some_and(|approval| approval.id == request.id && approval.code.is_some());
            let controls = if request.taken {
                vec![Value::new(plain(tk), t("Another device is answering it.")).into_any_element()]
            } else if shown {
                vec![
                    button(
                        tk,
                        medium,
                        ("account-join-approve", index),
                        t("Compare codes…"),
                        set(cx, "account-join-approve", request.id.clone()),
                    )
                    .into_any_element(),
                ]
            } else {
                vec![
                    button(
                        tk,
                        medium,
                        ("account-join-open", index),
                        t("Show code"),
                        set(cx, "account-join-open", request.id.clone()),
                    )
                    .into_any_element(),
                    button(
                        tk,
                        medium,
                        ("account-join-deny", index),
                        t("Deny"),
                        set(cx, "account-join-deny", request.id.clone()),
                    )
                    .into_any_element(),
                ]
            };
            row(
                tk,
                medium,
                request.name.clone(),
                Some(detail.into()),
                controls,
            )
        })
        .collect();
    Some(
        group(
            tk,
            t("Sign-in requests"),
            t("A device that signed in to this account asks for its key. Approve only your own device, after comparing the codes."),
            card(tk, rows),
        )
        .into_any_element(),
    )
}

/// A deletion asked for on the website, at the top of the signed-in page.
pub(super) fn deletion(
    view: &View,
    look: &Look,
    cx: &Context<BrowserWindow>,
) -> Option<AnyElement> {
    let deletion = view.deletion.as_ref()?;
    let (tk, medium) = (look.tk, look.medium);
    let keep = || {
        button(
            tk,
            medium,
            "account-deletion-cancel",
            t("Keep account"),
            set(cx, "account-deletion-cancel", "confirm"),
        )
        .into_any_element()
    };
    let line = match deletion.due_at {
        Some(due) => row(
            tk,
            medium,
            phrase("This account will be deleted on {}.", &[&device_time(due)]),
            Some(t("Someone asked on the website, signed in with Google, to delete it. Keep it if that was not you.").into()),
            vec![keep()],
        ),
        None => row(
            tk,
            medium,
            t("Deletion asked for on the website"),
            Some(t("Someone signed in with Google on the website asked to delete this account and everything synced to it. Delete it here, or keep it if that was not you.").into()),
            vec![
                keep(),
                button(tk, medium, "account-deletion-confirm", t("Delete account…"), set(cx, "account-deletion-confirm", "show")).into_any_element(),
            ],
        ),
    };
    Some(group(tk, t("Account deletion"), "", card(tk, vec![line])).into_any_element())
}

/// The providers of a signed-in account: each linked or to link, and deleting an account with no
/// password through a fresh sign-in at one of its providers.
pub(super) fn provider_rows(
    view: &View,
    look: &Look,
    cx: &Context<BrowserWindow>,
) -> Vec<AnyElement> {
    let (tk, medium) = (look.tk, look.medium);
    let linked = |provider: Provider| view.providers.iter().any(|name| name == provider.name());
    let mut rows = Vec::new();
    for provider in Provider::ALL {
        let said = words(provider);
        if linked(provider) {
            rows.push(row(
                tk,
                medium,
                t(said.name),
                Some(t(said.signs_in).into()),
                Vec::new(),
            ));
        } else if provider.available() {
            let link = button(
                tk,
                medium,
                SharedString::from(format!("account-link-{}", provider.name())),
                t(said.link),
                set(cx, action(provider, "-link"), "link"),
            );
            rows.push(row(
                tk,
                medium,
                t(said.name),
                Some(t(said.also).into()),
                vec![link.into_any_element()],
            ));
        }
    }
    if !view.password {
        let proof = Provider::ALL
            .into_iter()
            .find(|provider| linked(*provider) && provider.available())
            .unwrap_or(Provider::Google);
        rows.push(row(
            tk,
            medium,
            t("Permanently delete your Sid account"),
            None,
            vec![
                button(
                    tk,
                    medium,
                    "account-provider-delete",
                    t("Delete account"),
                    open_sheet(cx, format!("{PROVIDER_DELETE}{}", proof.name())),
                )
                .into_any_element(),
            ],
        ));
    }
    rows
}
