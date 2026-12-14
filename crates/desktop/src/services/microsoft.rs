//! Signing in to a Sid account with Microsoft (`sid-server/docs/federated-sign-in.md` 4.11), as with Google
//! (`super::google::IdentitySignIn`): Microsoft's page in a tab of Sid's own window, OAuth 2.0 with PKCE and a loopback
//! redirect (RFC 8252), with Sid's app registration in Microsoft Entra for personal and work or school accounts
//! (`common`). The registration is a public client: there is no secret. It asks for `openid email profile` and
//! Microsoft Graph's `User.Read`, with the account server's nonce, and keeps the ID token, which goes to the account
//! server at once, and the access token only for the one call that fetches the person's photo.

use std::sync::atomic::{AtomicBool, Ordering};

use base64::{Engine, engine::general_purpose::URL_SAFE_NO_PAD};
use ring::digest::{SHA256, digest};
use serde_json::Value;
use zeroize::Zeroizing;

use super::{google::loopback, http};

const AUTHORIZATION: &str = "https://login.microsoftonline.com/common/oauth2/v2.0/authorize";
const TOKEN: &str = "https://login.microsoftonline.com/common/oauth2/v2.0/token";
const SCOPE: &str = "openid email profile User.Read";

/// The application (client) id of Sid's app registration: from the environment Sid runs in, else the one built into
/// this copy of Sid (`packaging/release.py` hands the runner's `SID_SIGNIN_MICROSOFT_CLIENT_ID` to the compiler). It is
/// not a secret.
fn client_id() -> Option<String> {
    let clean = |value: Option<&str>| {
        value
            .map(str::trim)
            .filter(|value| !value.is_empty())
            .map(str::to_owned)
    };
    clean(
        std::env::var("SID_SIGNIN_MICROSOFT_CLIENT_ID")
            .ok()
            .as_deref(),
    )
    .or_else(|| clean(option_env!("SID_SIGNIN_MICROSOFT_CLIENT_ID")))
}

/// Whether this copy of Sid can sign in with Microsoft (the button shows only then).
pub(crate) fn available() -> bool {
    client_id().is_some()
}

/// What a Microsoft sign-in gives back: the ID token for the account server, and Graph's access token for the photo.
pub(crate) struct Tokens {
    pub(crate) id_token: Zeroizing<String>,
    pub(crate) access_token: Option<Zeroizing<String>>,
}

/// One Microsoft sign-in for a Sid account, from the authorization page to the tokens.
pub(crate) struct IdentitySignIn {
    client_id: String,
    callback: loopback::Callback,
    redirect: String,
    verifier: Zeroizing<String>,
    state: String,
    pub(crate) url: String,
}

impl IdentitySignIn {
    /// Prepares the sign-in for the account server's `nonce`; open `url` in a tab, then `finish`.
    pub(crate) fn begin(nonce: &str) -> Result<Self, String> {
        let client_id = client_id().ok_or(
            "This copy of Sid has no Microsoft sign-in client. Sign in with an email and password instead.",
        )?;
        let callback = loopback::Callback::bind()?;
        let redirect = by_name(&callback.url);
        let state = random_text()?;
        let verifier = Zeroizing::new(random_text()?);
        let challenge = URL_SAFE_NO_PAD.encode(digest(&SHA256, verifier.as_bytes()));
        let url = authorization_url(&client_id, &redirect, &state, &challenge, nonce)?;
        Ok(Self {
            client_id,
            callback,
            redirect,
            verifier,
            state,
            url,
        })
    }

    /// Waits for Microsoft to send the person back (three minutes at most) and trades the code for the tokens.
    pub(crate) fn finish(self, cancelled: &AtomicBool) -> Result<Tokens, String> {
        let code = Zeroizing::new(
            self.callback
                .wait(&self.state, cancelled)
                .map_err(microsofts)?,
        );
        let response = http::post_form(
            TOKEN,
            &[
                ("client_id", self.client_id.as_str()),
                ("grant_type", "authorization_code"),
                ("code", &code),
                ("redirect_uri", &self.redirect),
                ("code_verifier", &self.verifier),
            ],
        )?;
        if cancelled.load(Ordering::Relaxed) {
            return Err("Sign-in canceled.".into());
        }
        tokens_of(&response)
    }
}

/// The listener's address under the name `localhost`: Microsoft lets a registration name the loopback only so from
/// its portal (`http://localhost/callback`), and ignores the port.
fn by_name(url: &str) -> String {
    url.replacen("http://127.0.0.1:", "http://localhost:", 1)
}

/// The listener speaks of Google, whose sign-in it was made for; these are Microsoft's.
fn microsofts(error: String) -> String {
    match error.as_str() {
        "Google sign-in timed out." => "Microsoft sign-in timed out.".into(),
        "Google access was declined." => "Microsoft access was declined.".into(),
        _ => error,
    }
}

fn authorization_url(
    client_id: &str,
    redirect: &str,
    state: &str,
    challenge: &str,
    nonce: &str,
) -> Result<String, String> {
    let mut url = url::Url::parse(AUTHORIZATION)
        .map_err(|_| "Microsoft's authorization address is invalid.")?;
    url.query_pairs_mut().extend_pairs([
        ("client_id", client_id),
        ("redirect_uri", redirect),
        ("response_type", "code"),
        ("response_mode", "query"),
        ("scope", SCOPE),
        ("state", state),
        ("nonce", nonce),
        ("code_challenge_method", "S256"),
        ("code_challenge", challenge),
        // The person picks which Microsoft account; nothing is kept for later, so no offline access.
        ("prompt", "select_account"),
    ]);
    Ok(url.into())
}

/// The ID token of Microsoft's token answer (the account server checks it; Sid does not read it), and Graph's access
/// token when there is one.
fn tokens_of(body: &Value) -> Result<Tokens, String> {
    let id_token = body["id_token"]
        .as_str()
        .filter(|token| !token.is_empty() && token.len() <= 8 * 1024)
        .map(|token| Zeroizing::new(token.to_owned()))
        .ok_or("Microsoft did not return a sign-in token.")?;
    let access_token = body["access_token"]
        .as_str()
        .filter(|token| !token.is_empty() && token.len() <= 16 * 1024)
        .map(|token| Zeroizing::new(token.to_owned()));
    Ok(Tokens {
        id_token,
        access_token,
    })
}

fn random_text() -> Result<String, String> {
    let mut bytes = Zeroizing::new([0; 32]);
    getrandom::fill(&mut *bytes).map_err(|_| "Could not start a secure sign-in.")?;
    Ok(URL_SAFE_NO_PAD.encode(bytes.as_slice()))
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn the_authorization_asks_for_sign_in_and_the_photo_with_the_servers_nonce() {
        let url = authorization_url(
            "11111111-2222-3333-4444-555555555555",
            "http://localhost:5000/callback",
            "state-1",
            "challenge-1",
            "nonce-1",
        )
        .unwrap();
        let parsed = url::Url::parse(&url).unwrap();
        assert_eq!(parsed.host_str(), Some("login.microsoftonline.com"));
        assert_eq!(parsed.path(), "/common/oauth2/v2.0/authorize");
        let pairs: std::collections::HashMap<_, _> = parsed.query_pairs().into_owned().collect();
        assert_eq!(pairs["scope"], "openid email profile User.Read");
        assert_eq!(pairs["nonce"], "nonce-1");
        assert_eq!(pairs["state"], "state-1");
        assert_eq!(pairs["code_challenge_method"], "S256");
        assert_eq!(pairs["response_mode"], "query");
        assert_eq!(pairs["redirect_uri"], "http://localhost:5000/callback");
        assert!(
            !pairs["scope"].contains("offline_access"),
            "no refresh token"
        );
        assert!(!pairs.contains_key("client_secret"));
    }

    #[test]
    fn the_redirect_names_the_loopback_as_microsoft_registers_it() {
        assert_eq!(
            by_name("http://127.0.0.1:49152/callback"),
            "http://localhost:49152/callback"
        );
        let callback = loopback::Callback::bind().unwrap();
        let redirect = by_name(&callback.url);
        let parsed = url::Url::parse(&redirect).unwrap();
        assert_eq!(parsed.host_str(), Some("localhost"));
        assert_eq!(parsed.path(), "/callback");
        assert!(parsed.port().is_some());
    }

    #[test]
    fn the_tokens_are_taken_from_the_answer_and_errors_name_microsoft() {
        let tokens = tokens_of(&json!({
            "token_type": "Bearer", "access_token": "graph", "id_token": "header.claims.signature",
        }))
        .unwrap();
        assert_eq!(tokens.id_token.as_str(), "header.claims.signature");
        assert_eq!(
            tokens.access_token.as_deref().map(String::as_str),
            Some("graph")
        );
        assert!(tokens_of(&json!({ "access_token": "a" })).is_err());
        assert!(
            tokens_of(&json!({ "id_token": "x" }))
                .unwrap()
                .access_token
                .is_none()
        );
        assert_eq!(
            microsofts("Google sign-in timed out.".into()),
            "Microsoft sign-in timed out."
        );
        assert_eq!(microsofts("Sign-in canceled.".into()), "Sign-in canceled.");
    }
}
