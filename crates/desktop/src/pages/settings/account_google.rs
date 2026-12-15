//! Settings > Sid Account with Google or Microsoft (`sid-server/docs/federated-sign-in.md`): the sign-up offered for
//! a provider account with no Sid account, this computer waiting for the account key, other devices asking this one
//! for it, and the providers of a signed-in account.

use crate::{
    app::account::{JoinStatus, PendingView, SignupView, View},
    services::sign_in::Provider,
};

use super::{
    account::{BACK, account_field, device_time, secret},
    controls::*,
};

/// What the pages say of one provider.
struct Words {
    name: &'static str,
    no_account: &'static str,
    signed_in_as: &'static str,
    signed_in: &'static str,
    start_over: &'static str,
    signs_in: &'static str,
    also: &'static str,
    link: &'static str,
    delete: &'static str,
}

fn words(provider: Provider) -> Words {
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
        },
    }
}

/// A page's action for a sign-in with `provider`: `account-google-link`, `account-microsoft-delete`, ...
fn action_for(provider: Provider, what: &str) -> String {
    format!("account-{}{what}", provider.name())
}

pub(super) fn signup(view: &SignupView) -> String {
    let detail = match view.email.as_deref() {
        Some(email) => phrase("No Sid account uses {} yet.", &[&email]),
        None => Text::Words(words(view.provider).no_account),
    };
    let fields = hidden("value", "confirm")
        + &account_field(
            "invite",
            "Invite code (only if the server asks for one)",
            "text",
            "off",
            "",
            "",
            128,
        );
    let actions = form("account-google-create", BACK, &fields, "Create account")
        + &submit("account-google-cancel", "confirm", BACK, "Cancel");
    group(
        "Create your Sid account",
        detail,
        &row(
            "This computer makes your account’s keys",
            "Your synced data is encrypted with keys only your devices hold. Sid shows a recovery key once: keep it, it is the way back if you lose every device.",
            &actions,
        ),
    )
}

pub(super) fn pending(view: &PendingView, password: bool) -> String {
    let again = submit("account-join-again", "ask", BACK, "Ask again");
    let mut rows = match view.status {
        JoinStatus::Waiting => row(
            "Approve this computer on one of your devices",
            "Open Sid on a device that is signed in. A request appears there; open it to see a code.",
            "",
        ),
        JoinStatus::Showing => row(
            phrase(
                "Code: {}",
                &[&spaced(view.code.as_deref().unwrap_or_default())],
            ),
            "Check that your other device shows the same code, then approve there.",
            "",
        ),
        JoinStatus::Denied => row("The request was denied.", "", &again),
        JoinStatus::Expired => row("The request ran out.", "", &again),
        JoinStatus::Unreachable => row("Sid couldn’t reach the account server.", "", &again),
    };
    if view.recovery {
        rows.push_str(&row(
            "Use your recovery key instead",
            "",
            &unlock_sheet(
                "Unlock with recovery key",
                "account-pending-recovery",
                &secret("recovery", "Recovery key", "off"),
            ),
        ));
    }
    if view.password {
        rows.push_str(&row(
            "Use your password instead",
            "",
            &unlock_sheet(
                "Unlock with password",
                "account-pending-password",
                &secret("password", "Password", "current-password"),
            ),
        ));
    }
    if !password && !view.password {
        rows.push_str(&row(
            "Lost every device and the recovery key?",
            "",
            &confirm(
                &action_for(view.provider, "-start-over"),
                "confirm",
                BACK,
                "Start over",
                words(view.provider).start_over,
            ),
        ));
    }
    rows.push_str(&row(
        "",
        "",
        &submit("account-google-cancel", "confirm", BACK, "Cancel sign-in"),
    ));
    let said = words(view.provider);
    let detail = match view.email.as_deref() {
        Some(email) => phrase(said.signed_in_as, &[&email]),
        None => Text::Words(said.signed_in),
    };
    group("Finish signing in", detail, &rows)
}

/// Other devices asking this one for the account key, on the signed-in page.
pub(super) fn requests(view: &View) -> String {
    if view.join_requests.is_empty() {
        return String::new();
    }
    let mut rows = String::new();
    for request in &view.join_requests {
        let detail = phrase(
            "{} · asked {}",
            &[&request.platform, &device_time(request.created_at)],
        );
        let shown = view
            .approval
            .as_ref()
            .filter(|approval| approval.id == request.id && approval.code.is_some());
        let control = if request.taken {
            "Another device is answering it.".into_text().html()
        } else if shown.is_some() {
            submit("account-join-approve", &request.id, BACK, "Compare codes…")
        } else {
            submit("account-join-open", &request.id, BACK, "Show code")
                + &submit("account-join-deny", &request.id, BACK, "Deny")
        };
        rows.push_str(&row(data(&request.name), detail, &control));
    }
    group(
        "Sign-in requests",
        "A device that signed in to this account asks for its key. Approve only your own device, after comparing the codes.",
        &rows,
    )
}

/// A deletion asked for on the website, at the top of the signed-in page.
pub(super) fn deletion(view: &View) -> String {
    let Some(deletion) = view.deletion.as_ref() else {
        return String::new();
    };
    let keep = submit("account-deletion-cancel", "confirm", BACK, "Keep account");
    let row = match deletion.due_at {
        Some(due) => row(
            phrase("This account will be deleted on {}.", &[&device_time(due)]),
            "Someone asked on the website, signed in with Google, to delete it. Keep it if that was not you.",
            &keep,
        ),
        None => row(
            "Deletion asked for on the website",
            "Someone signed in with Google on the website asked to delete this account and everything synced to it. Delete it here, or keep it if that was not you.",
            &(keep + &submit("account-deletion-confirm", "show", BACK, "Delete account…")),
        ),
    };
    group("Account deletion", "", &row)
}

/// The provider rows of the signed-in page: each provider linked or to link, and deleting an account that has no
/// password with a fresh sign-in at one of its own providers.
pub(super) fn signed_in_rows(view: &View) -> String {
    signed_in_rows_with(view, Provider::available)
}

fn signed_in_rows_with(view: &View, available: impl Fn(Provider) -> bool) -> String {
    let linked = |provider: Provider| view.providers.iter().any(|name| name == provider.name());
    let mut rows = String::new();
    for provider in Provider::ALL {
        let said = words(provider);
        if linked(provider) {
            rows.push_str(&row(said.name, said.signs_in, ""));
        } else if available(provider) {
            let link = submit(&action_for(provider, "-link"), "link", BACK, said.link);
            rows.push_str(&row(said.name, said.also, &link));
        }
    }
    if !view.password {
        let proof = Provider::ALL
            .into_iter()
            .find(|provider| linked(*provider) && available(*provider))
            .unwrap_or(Provider::Google);
        rows.push_str(&row(
            "Permanently delete your Sid account",
            "",
            &confirm(
                &action_for(proof, "-delete"),
                "confirm",
                BACK,
                "Delete account",
                words(proof).delete,
            ),
        ));
    }
    rows
}

fn unlock_sheet(title: &'static str, action: &str, fields: &str) -> String {
    sheet(
        title,
        title,
        "",
        &(form(action, BACK, fields, "Unlock")
            + &format!(r#"<div class="sheet-actions">{}</div>"#, cancel_button())),
        None,
    )
}

/// Six digits as two groups of three, the way both devices show them.
fn spaced(code: &str) -> String {
    if code.len() == 6 && code.is_ascii() {
        format!("{} {}", &code[..3], &code[3..])
    } else {
        code.to_owned()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn codes_are_shown_in_two_groups() {
        assert_eq!(spaced("042917"), "042 917");
        assert_eq!(spaced("12"), "12");
    }

    #[test]
    fn the_waiting_page_offers_each_way_to_the_key_in_english_and_korean() {
        let view = PendingView {
            provider: Provider::Google,
            email: Some("kim@gmail.com".into()),
            password: false,
            recovery: true,
            code: Some("042917".into()),
            status: JoinStatus::Showing,
        };
        let (english, _) = crate::locale::testing::drawn_in(false, || pending(&view, false));
        let (korean, missing) = crate::locale::testing::drawn_in(true, || pending(&view, false));
        assert!(missing.is_empty(), "missing Korean for {missing:?}");
        assert!(english.contains("042 917") && korean.contains("042 917"));
        assert!(english.contains("account-pending-recovery"));
        assert!(english.contains("account-google-start-over"));
        assert!(!english.contains("account-pending-password"));
    }

    #[test]
    fn requests_and_the_sign_up_draw_in_korean_too() {
        let view = View {
            join_requests: vec![crate::app::account::JoinView {
                id: "j1".into(),
                name: "Kim's iPhone".into(),
                platform: "ios".into(),
                created_at: 1_800_000_000,
                taken: false,
            }],
            ..View::default()
        };
        let waiting = View {
            deletion: Some(crate::app::account::DeletionView {
                status: "confirm".into(),
                requested_at: 1_800_000_000,
                due_at: None,
            }),
            ..View::default()
        };
        let scheduled = View {
            deletion: Some(crate::app::account::DeletionView {
                status: "scheduled".into(),
                requested_at: 1_800_000_000,
                due_at: Some(1_800_259_200),
            }),
            ..View::default()
        };
        let (english, _) = crate::locale::testing::drawn_in(false, || requests(&view));
        let asked = deletion(&waiting);
        assert!(
            asked.contains("account-deletion-cancel") && asked.contains("account-deletion-confirm")
        );
        assert!(!deletion(&scheduled).contains("account-deletion-confirm"));
        let (_, missing) = crate::locale::testing::drawn_in(true, || {
            deletion(&waiting)
                + &deletion(&scheduled)
                + &requests(&view)
                + &signup(&SignupView {
                    provider: Provider::Google,
                    email: Some("kim@gmail.com".into()),
                })
                + &signup(&SignupView {
                    provider: Provider::Microsoft,
                    email: None,
                })
                + &signed_in_rows_with(&view, |_| true)
        });
        assert!(missing.is_empty(), "missing Korean for {missing:?}");
        assert!(english.contains("account-join-open") && english.contains("Kim"));
        // The sign-up posts its invite field, which may stay empty.
        let offer = signup(&SignupView {
            provider: Provider::Google,
            email: None,
        });
        assert!(offer.contains("account-google-create") && offer.contains(r#"name="invite""#));
        assert!(!offer.contains(
            r#"name="invite" autocomplete="off" value="" placeholder="" maxlength="128" required"#
        ));
    }
}
