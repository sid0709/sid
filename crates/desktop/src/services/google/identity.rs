//! Signing in to a Sid account with Google (`sid-server/docs/federated-sign-in.md` 4.1): Google's page in a tab of
//! Sid's own window, as Chrome signs in to Google in a tab of its own, OAuth 2.0 with PKCE and a loopback redirect
//! (RFC 8252), with Sid's own "Desktop app" client for sign-in. It asks for
//! `openid email profile` only, with the account server's nonce, and keeps nothing but the ID token, which goes to the
//! account server at once. Gmail and Calendar connect with another client (`super::SignIn`).

use std::sync::atomic::{AtomicBool, Ordering};

use base64::{Engine, engine::general_purpose::URL_SAFE_NO_PAD};
use ring::digest::{SHA256, digest};
use serde_json::Value;
use zeroize::Zeroizing;

use super::{AUTHORIZATION, Client, loopback, pair, random_text};

impl Client {
    /// The sign-in client: from the environment Sid runs in, else the pair built into this copy of Sid
    /// (`packaging/release.py` hands the runner's `SID_SIGNIN_GOOGLE_CLIENT_ID` and `SID_SIGNIN_GOOGLE_CLIENT_SECRET` to
    /// the compiler). Never the Gmail client: the two are separate so that signing in asks for nothing more.
    fn sign_in() -> Result<Self, String> {
        let read = |key: &str| std::env::var(key).ok();
        let (id, secret) = pair(
            (
                read("SID_SIGNIN_GOOGLE_CLIENT_ID"),
                read("SID_SIGNIN_GOOGLE_CLIENT_SECRET"),
            ),
            (
                option_env!("SID_SIGNIN_GOOGLE_CLIENT_ID"),
                option_env!("SID_SIGNIN_GOOGLE_CLIENT_SECRET"),
            ),
        )
        .ok_or("This copy of Sid has no Google sign-in client. Sign in with an email and password instead.")?;
        Ok(Self {
            id,
            secret: Zeroizing::new(secret),
        })
    }
}

/// Whether this copy of Sid can sign in with Google (the button shows only then).
pub(crate) fn available() -> bool {
    Client::sign_in().is_ok()
}

/// One Google sign-in for a Sid account, from the authorization page to the ID token.
pub(crate) struct IdentitySignIn {
    client: Client,
    callback: loopback::Callback,
    verifier: Zeroizing<String>,
    state: String,
    pub(crate) url: String,
}

impl IdentitySignIn {
    /// Prepares the sign-in for the account server's `nonce`; open `url` in a tab, then `finish`.
    pub(crate) fn begin(nonce: &str) -> Result<Self, String> {
        let client = Client::sign_in()?;
        let callback = loopback::Callback::bind()?;
        let state = random_text()?;
        let verifier = Zeroizing::new(random_text()?);
        let challenge = URL_SAFE_NO_PAD.encode(digest(&SHA256, verifier.as_bytes()));
        let url = authorization_url(&client.id, &callback.url, &state, &challenge, nonce)?;
        Ok(Self {
            client,
            callback,
            verifier,
            state,
            url,
        })
    }

    /// Waits for Google to send the person back (three minutes at most) and trades the code for the ID token.
    pub(crate) fn finish(self, cancelled: &AtomicBool) -> Result<Zeroizing<String>, String> {
        let code = Zeroizing::new(self.callback.wait(&self.state, cancelled)?);
        let response = self.client.tokens(&[
            ("grant_type", "authorization_code"),
            ("code", &code),
            ("redirect_uri", &self.callback.url),
            ("code_verifier", &self.verifier),
        ])?;
        if cancelled.load(Ordering::Relaxed) {
            return Err("Sign-in canceled.".into());
        }
        id_token_of(&response)
    }
}

fn authorization_url(
    client_id: &str,
    redirect: &str,
    state: &str,
    challenge: &str,
    nonce: &str,
) -> Result<String, String> {
    let mut url =
        url::Url::parse(AUTHORIZATION).map_err(|_| "Google's authorization address is invalid.")?;
    url.query_pairs_mut().extend_pairs([
        ("client_id", client_id),
        ("redirect_uri", redirect),
        ("response_type", "code"),
        ("scope", "openid email profile"),
        ("state", state),
        ("nonce", nonce),
        ("code_challenge_method", "S256"),
        ("code_challenge", challenge),
        // The person picks which Google account; nothing is kept for later, so no offline access.
        ("prompt", "select_account"),
    ]);
    Ok(url.into())
}

/// The ID token of Google's token answer. The account server checks it; Sid does not read it.
fn id_token_of(body: &Value) -> Result<Zeroizing<String>, String> {
    body["id_token"]
        .as_str()
        .filter(|token| !token.is_empty() && token.len() <= 8 * 1024)
        .map(|token| Zeroizing::new(token.to_owned()))
        .ok_or_else(|| "Google did not return a sign-in token.".into())
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn the_authorization_asks_for_sign_in_only_with_the_servers_nonce() {
        let url = authorization_url(
            "client.apps.googleusercontent.com",
            "http://127.0.0.1:5000/callback",
            "state-1",
            "challenge-1",
            "nonce-1",
        )
        .unwrap();
        let parsed = url::Url::parse(&url).unwrap();
        assert_eq!(parsed.host_str(), Some("accounts.google.com"));
        let pairs: std::collections::HashMap<_, _> = parsed.query_pairs().into_owned().collect();
        assert_eq!(pairs["scope"], "openid email profile");
        assert_eq!(pairs["nonce"], "nonce-1");
        assert_eq!(pairs["code_challenge_method"], "S256");
        assert_eq!(pairs["redirect_uri"], "http://127.0.0.1:5000/callback");
        assert!(!pairs.contains_key("access_type"), "no offline access");
    }

    #[test]
    fn only_the_id_token_is_taken_from_the_answer() {
        let token =
            id_token_of(&json!({ "access_token": "a", "id_token": "header.claims.signature" }))
                .unwrap();
        assert_eq!(token.as_str(), "header.claims.signature");
        assert!(id_token_of(&json!({ "access_token": "a" })).is_err());
        assert!(id_token_of(&json!({ "id_token": "" })).is_err());
    }
}
