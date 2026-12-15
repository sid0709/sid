//! Settings > Sid Account before a sign-in, as Chrome's "You and Google" is: one card with the offer to sign in and the
//! profile's own rows. A Sid account signs in only with a provider (`Provider::SHOWN`: Google for now); there is no
//! email and password sign-in.

use crate::{app::account::server_address, services::sign_in::Provider};

use super::{
    PageSnapshot,
    account::{BACK, account_field},
    controls::*,
    esc,
};

/// The account server a sign-in goes to: the profile's own, else the one this copy of Sid offers.
fn server(snapshot: &PageSnapshot) -> &str {
    let saved = snapshot.preferences.account.server.as_str();
    if saved.is_empty() {
        option_env!("SID_SERVER_URL").unwrap_or_default()
    } else {
        saved
    }
}

pub(super) fn signed_out(snapshot: &PageSnapshot) -> String {
    let server = server(snapshot);
    promo(server, snapshot.profile_id)
}

/// Chrome's "Make Chrome your own": the art, one button, and the profile's rows.
fn promo(server: &str, profile: Option<u64>) -> String {
    let sign_in = sign_in_buttons(server, &Provider::offered());
    let mut rows = format!(
        r#"<div class="row account-promo-head">{}{sign_in}</div>"#,
        description(
            "Make Sid your own",
            "To get your passwords, bookmarks, and more on all your devices, sign in to Sid",
        )
    );
    if let Some(id) = profile {
        rows.push_str(&row_button(
            "profile-edit",
            &id.to_string(),
            BACK,
            "Customize profile",
        ));
    }
    rows.push_str(&row_button(
        "import-profile",
        "open",
        BACK,
        "Import bookmarks and settings",
    ));
    format!(
        r#"<section class="section account-promo"><div class="card">{ART}{rows}</div></section>"#
    )
}

/// "Continue with Google", and beside it each other provider this copy of Sid offers; the first is the main button.
/// A build without any sign-in client says so: Sid has no other way to sign in.
fn sign_in_buttons(server: &str, offered: &[Provider]) -> String {
    if offered.is_empty() {
        return format!(
            r#"<span class="detail">{}</span>"#,
            "This copy of Sid was built without Google sign-in."
                .into_text()
                .html()
        );
    }
    offered
        .iter()
        .enumerate()
        .map(|(at, provider)| {
            let label = match provider {
                Provider::Google => "Continue with Google",
                Provider::Microsoft => "Continue with Microsoft",
            };
            provider_button(server, *provider, label, at == 0)
        })
        .collect()
}

/// A provider's sign-in. Chrome asks for no server: a known one goes along unseen.
fn provider_button(server: &str, provider: Provider, label: &'static str, primary: bool) -> String {
    let server_field = if server_address(server).is_some() {
        hidden("server", server)
    } else {
        account_field(
            "server",
            "Account server address",
            "url",
            "url",
            server,
            "https://",
            400,
        )
    };
    format!(
        r#"<form class="form-controls" method="post" action="{}"><!--sid-form-token-->{server_field}<button class="button{}" type="submit">{}</button></form>"#,
        esc(&action(&format!("account-{}", provider.name()), BACK)),
        if primary { " primary" } else { "" },
        label.into_text().html(),
    )
}

/// A laptop and a phone among clouds and the colours of the things that sync, as on Chrome's card.
const ART: &str = r#"<svg class="account-art" viewBox="0 0 720 150" preserveAspectRatio="xMidYMid slice" aria-hidden="true" focusable="false"><g class="sky"><circle cx="64" cy="54" r="30"/><circle cx="112" cy="122" r="48"/><circle cx="196" cy="150" r="34"/><circle cx="560" cy="138" r="40"/><circle cx="640" cy="44" r="34"/><circle cx="700" cy="110" r="46"/></g><rect class="device" x="296" y="56" width="128" height="78" rx="9"/><rect class="screen" x="306" y="66" width="108" height="58" rx="5"/><rect class="tile" x="322" y="84" width="22" height="22" rx="5"/><rect class="tile" x="352" y="92" width="40" height="8" rx="4"/><rect class="device" x="276" y="134" width="168" height="8" rx="4"/><rect class="device" x="440" y="38" width="38" height="70" rx="9"/><rect class="screen" x="447" y="47" width="24" height="52" rx="5"/><circle class="dot-a" cx="288" cy="40" r="8"/><circle class="dot-b" cx="318" cy="20" r="6"/><circle class="dot-c" cx="352" cy="12" r="9"/><circle class="dot-d" cx="390" cy="16" r="5"/><circle class="dot-a" cx="420" cy="26" r="6"/><circle class="dot-b" cx="270" cy="70" r="4"/></svg>"#;

#[cfg(test)]
mod tests {
    use super::*;

    fn snapshot() -> PageSnapshot {
        let profile = browser_core::Profile::default();
        let mut snap = super::super::super::snapshot(&profile, false, "Profile", "", false, true);
        snap.profile_id = Some(2);
        snap.preferences.account.server = "https://sync.example.org".into();
        snap
    }

    /// The page without its sheets, which stay closed until a button opens one.
    fn outside_sheets(html: &str) -> String {
        let mut rest = html;
        let mut out = String::new();
        while let Some(open) = rest.find("<dialog") {
            out.push_str(&rest[..open]);
            let close = rest[open..].find("</dialog>").map_or(rest.len(), |end| open + end + 9);
            rest = &rest[close..];
        }
        out + rest
    }

    #[test]
    fn the_signed_out_page_offers_one_sign_in_as_chrome_does() {
        let snap = snapshot();
        let (english, _) = crate::locale::testing::drawn_in(false, || signed_out(&snap));
        let (korean, missing) = crate::locale::testing::drawn_in(true, || signed_out(&snap));
        assert!(missing.is_empty(), "missing Korean for {missing:?}");
        assert!(english.contains("Make Sid your own") && korean.contains("나만의 Sid 만들기"));
        let google = crate::services::google::sign_in_available();
        assert_eq!(
            outside_sheets(&english).matches("button primary").count(),
            usize::from(google)
        );
        if !google {
            assert!(english.contains("built without Google sign-in"));
        }
        assert!(english.contains(r#"action="sid://settings/apply/profile-edit?back=account""#));
        assert!(english.contains(r#"name="value" value="2""#));
        assert!(english.contains(r#"action="sid://settings/apply/import-profile?back=account""#));
        if crate::services::google::sign_in_available() {
            assert!(english.contains(
                r#"<input type="hidden" name="server" value="https://sync.example.org">"#
            ));
        }
    }

    #[test]
    fn google_and_microsoft_each_get_a_button_and_one_is_the_main_one() {
        let server = "https://sync.example.org";
        let both = [Provider::Google, Provider::Microsoft];
        let (english, _) =
            crate::locale::testing::drawn_in(false, || sign_in_buttons(server, &both));
        let (korean, missing) =
            crate::locale::testing::drawn_in(true, || sign_in_buttons(server, &both));
        assert!(missing.is_empty(), "missing Korean for {missing:?}");
        assert!(
            english.contains("Continue with Google") && english.contains("Continue with Microsoft")
        );
        assert!(korean.contains("Microsoft로 계속하기"));
        assert_eq!(english.matches("button primary").count(), 1);
        assert!(english.contains(r#"action="sid://settings/apply/account-google?back=account""#));
        assert!(
            english.contains(r#"action="sid://settings/apply/account-microsoft?back=account""#)
        );
        assert!(
            english.find("account-google").unwrap() < english.find("account-microsoft").unwrap()
        );
        let only = sign_in_buttons(server, &[Provider::Google]);
        assert!(only.contains("Continue with Google") && only.contains("account-google"));
        assert_eq!(only.matches("button primary").count(), 1);
        let (none, missing) =
            crate::locale::testing::drawn_in(true, || sign_in_buttons(server, &[]));
        assert!(missing.is_empty(), "missing Korean for {missing:?}");
        assert!(!none.contains("<form") && !none.contains("button"));
    }

    #[test]
    fn there_is_no_email_or_password_sign_in() {
        let html = signed_out(&snapshot());
        for gone in [
            "account-login",
            "account-register",
            "account-recover",
            r#"type="password""#,
            "Other ways to sign in",
            "Email address",
        ] {
            assert!(!html.contains(gone), "{gone} is still offered");
        }
        // Only Google's button shows, even where this copy of Sid has Microsoft's client.
        assert_eq!(Provider::SHOWN, [Provider::Google]);
        assert!(Provider::offered().iter().all(|provider| *provider == Provider::Google));
    }
}
