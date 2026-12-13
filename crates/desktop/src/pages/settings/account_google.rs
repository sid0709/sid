//! Settings > Sid Account with Google (`sid-server/docs/federated-sign-in.md`): the Google button, the sign-up offered
//! for a Google account with no Sid account, this computer waiting for the account key, and other devices asking this
//! one for it.

use crate::app::account::{JoinStatus, PendingView, SignupView, View};

use super::{
    account::{BACK, account_field, device_time, secret},
    controls::*,
};

/// The Google row of the signed-out page, when this copy of Sid can sign in with Google.
pub(super) fn sign_in_row(server: &str) -> String {
    if !crate::services::google::sign_in_available() {
        return String::new();
    }
    let fields = account_field(
        "server",
        "Account server address",
        "url",
        "url",
        server,
        "https://",
        400,
    ) + &account_field(
        "device-name",
        "Device name (optional)",
        "text",
        "off",
        "",
        "",
        60,
    );
    row(
        "Google",
        "Sign in with your Google account. Your synced data stays end-to-end encrypted.",
        &form("account-google", BACK, &fields, "Continue with Google"),
    )
}

pub(super) fn signup(view: &SignupView) -> String {
    let detail = match view.email.as_deref() {
        Some(email) => phrase("No Sid account uses {} yet.", &[&email]),
        None => Text::Words("No Sid account uses this Google account yet."),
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
                "account-google-start-over",
                "confirm",
                BACK,
                "Start over",
                "This makes new keys and erases everything synced to this account. Your other devices are signed out. Sid asks you to sign in with Google again first.",
            ),
        ));
    }
    rows.push_str(&row(
        "",
        "",
        &submit("account-google-cancel", "confirm", BACK, "Cancel sign-in"),
    ));
    let detail = match view.email.as_deref() {
        Some(email) => phrase("Signed in with Google as {}.", &[&email]),
        None => Text::Words("Signed in with Google."),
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
        "A device that signed in with Google asks for this account’s key. Approve only your own device, after comparing the codes.",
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

/// The Google rows of the signed-in page: linking Google, and deleting an account that has no password.
pub(super) fn signed_in_rows(view: &View) -> String {
    let mut rows = String::new();
    if view.providers.iter().any(|provider| provider == "google") {
        rows.push_str(&row(
            "Google sign-in",
            "This account signs in with Google.",
            "",
        ));
    } else if crate::services::google::sign_in_available() {
        rows.push_str(&row(
            "Google sign-in",
            "Also sign in to this account with your Google account.",
            &submit("account-google-link", "link", BACK, "Link Google account"),
        ));
    }
    if !view.password {
        rows.push_str(&row(
            "Permanently delete your Sid account",
            "",
            &confirm(
                "account-google-delete",
                "confirm",
                BACK,
                "Delete account",
                "This permanently deletes your account and its synced data from the server. Sid asks you to sign in with Google again to confirm.",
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
                    email: Some("kim@gmail.com".into()),
                })
                + &signed_in_rows(&view)
        });
        assert!(missing.is_empty(), "missing Korean for {missing:?}");
        assert!(english.contains("account-join-open") && english.contains("Kim"));
        // The sign-up posts its invite field, which may stay empty.
        let offer = signup(&SignupView { email: None });
        assert!(offer.contains("account-google-create") && offer.contains(r#"name="invite""#));
        assert!(!offer.contains(
            r#"name="invite" autocomplete="off" value="" placeholder="" maxlength="128" required"#
        ));
    }
}
