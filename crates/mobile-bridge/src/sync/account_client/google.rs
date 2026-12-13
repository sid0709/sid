//! Signing in with Google on iPhone and iPad (`sid-server/docs/federated-sign-in.md` 4.1). The app shows Google's page
//! in `ASWebAuthenticationSession`; this side makes the address (OAuth 2.0 with PKCE and the iOS client's own scheme,
//! RFC 8252 7.1), checks what comes back, and trades the code for the ID token, which goes to the account server at
//! once. It asks for `openid email profile` only, with the account server's nonce, and keeps nothing.

use std::time::Duration;

use account::{IdentityToken, Reauth, transport::Method};
use base64::{Engine as _, engine::general_purpose::URL_SAFE_NO_PAD};
use sha2::{Digest as _, Sha256};

use super::{joining::MobileProviderOutcome, *};

const AUTHORIZATION: &str = "https://accounts.google.com/o/oauth2/v2/auth";
const TOKEN: &str = "https://oauth2.googleapis.com/token";
/// How every Google OAuth client id ends.
const CLIENT_SUFFIX: &str = ".apps.googleusercontent.com";

/// What the app opens for a Google sign-in: Google's page, and the scheme of the address that ends it.
#[derive(uniffi::Record)]
pub struct MobileGoogleStart {
    pub url: String,
    pub callback_scheme: String,
}

/// How the account signs in: whether it has a password, and whether a Google account or an Apple ID is linked.
#[derive(uniffi::Record)]
pub struct MobileSignInMethods {
    pub password: bool,
    pub google: bool,
    pub apple: bool,
}

/// One Google sign-in, from `google_begin` to `google_finish`.
pub(super) struct GoogleAttempt {
    server: String,
    client_id: String,
    redirect: String,
    state: String,
    verifier: Zeroizing<String>,
    nonce: String,
}

#[uniffi::export]
impl MobileAccount {
    /// Starts a Google sign-in to the account at `server` with the app's iOS client (`client_id`, from the build).
    /// Open `url` in `ASWebAuthenticationSession` with `callback_scheme`, then hand the address it ends on to
    /// `google_finish`. Asks the account server for the nonce: call off the UI thread.
    pub fn google_begin(
        &self,
        server: String,
        client_id: String,
    ) -> Result<MobileGoogleStart, SyncError> {
        self.ensure_enabled()?;
        if lock(&self.session).is_some() {
            return Err(failed("already signed in"));
        }
        self.begin_google(server, &client_id)
    }

    /// Starts a fresh Google sign-in for the signed-in account, to prove the person is its owner (deleting an account
    /// that has no password needs one). Then `delete_account_with_google`. Call off the UI thread.
    pub fn google_reauth_begin(&self, client_id: String) -> Result<MobileGoogleStart, SyncError> {
        self.ensure_enabled()?;
        if lock(&self.session).is_none() {
            return Err(SyncError::NotSignedIn);
        }
        let server = lock(&self.projection)
            .account
            .server
            .clone()
            .ok_or(SyncError::NotSignedIn)?;
        self.begin_google(server, &client_id)
    }

    /// Deletes the account and everything the server holds for it, with the fresh Google sign-in
    /// `google_reauth_begin` started. This device is signed out; what is on it stays. Call off the UI thread.
    pub fn delete_account_with_google(&self, callback_url: String) -> Result<(), SyncError> {
        let token = self.google_token_of(&callback_url)?;
        self.operate(|device| {
            device
                .sync
                .account()
                .delete_account_with(Reauth::Identity(&token))
        })
    }

    /// How the account signs in, for the delete button to ask for the password or for Google. Call off the UI thread.
    pub fn sign_in_methods(&self) -> Result<MobileSignInMethods, SyncError> {
        let info = self.operate(|device| device.sync.account().info())?;
        let linked = |provider: &str| {
            info.identities
                .iter()
                .any(|identity| identity.provider == provider)
        };
        Ok(MobileSignInMethods {
            password: info.password,
            google: linked("google"),
            apple: linked("apple"),
        })
    }

    /// Finishes the sign-in `google_begin` started, from the address `ASWebAuthenticationSession` ended on: trades the
    /// code for Google's ID token and signs this device in with it. Call off the UI thread.
    pub fn google_finish(&self, callback_url: String) -> Result<MobileProviderOutcome, SyncError> {
        let server = lock(&self.google)
            .as_ref()
            .map(|attempt| attempt.server.clone())
            .ok_or_else(|| failed("no Google sign-in in progress"))?;
        let token = self.google_token_of(&callback_url)?;
        self.provider_sign_in(&server, &token)
    }

    /// Forgets a Google sign-in the person closed before it finished.
    pub fn google_cancel(&self) {
        lock(&self.google).take();
    }
}

impl MobileAccount {
    fn begin_google(
        &self,
        server: String,
        client_id: &str,
    ) -> Result<MobileGoogleStart, SyncError> {
        let client_id = client_id.trim().to_owned();
        let scheme =
            callback_scheme(&client_id).ok_or_else(|| failed("no Google sign-in client"))?;
        let redirect = format!("{scheme}:/oauth2redirect");
        let nonce = Account::provider_nonce(&self.config(&server)?).map_err(error)?;
        let state = random_text()?;
        let verifier = Zeroizing::new(random_text()?);
        let challenge = URL_SAFE_NO_PAD.encode(Sha256::digest(verifier.as_bytes()));
        let url = authorization_url(&client_id, &redirect, &state, &challenge, &nonce);
        *lock(&self.google) = Some(GoogleAttempt {
            server,
            client_id,
            redirect,
            state,
            verifier,
            nonce,
        });
        Ok(MobileGoogleStart {
            url,
            callback_scheme: scheme,
        })
    }

    /// The Google sign-in in progress, finished from the address it ended on: its ID token with its nonce. The
    /// attempt is spent either way.
    fn google_token_of(&self, callback_url: &str) -> Result<IdentityToken, SyncError> {
        let attempt = lock(&self.google)
            .take()
            .ok_or_else(|| failed("no Google sign-in in progress"))?;
        let code = code_of(callback_url, &attempt.redirect, &attempt.state)?;
        let id_token = self.google_id_token(&attempt, &code)?;
        Ok(IdentityToken {
            provider: "google".into(),
            id_token: id_token.to_string(),
            nonce: attempt.nonce,
            code: None,
        })
    }

    fn google_id_token(
        &self,
        attempt: &GoogleAttempt,
        code: &str,
    ) -> Result<Zeroizing<String>, SyncError> {
        // An iOS client has no secret: the code verifier is the proof (RFC 7636).
        let body = Zeroizing::new(
            url::form_urlencoded::Serializer::new(String::new())
                .extend_pairs([
                    ("grant_type", "authorization_code"),
                    ("code", code),
                    ("redirect_uri", attempt.redirect.as_str()),
                    ("client_id", attempt.client_id.as_str()),
                    ("code_verifier", attempt.verifier.as_str()),
                ])
                .finish(),
        );
        let request = HttpRequest {
            method: Method::Post,
            url: TOKEN.into(),
            headers: vec![
                (
                    "Content-Type".into(),
                    "application/x-www-form-urlencoded".into(),
                ),
                ("Accept".into(), "application/json".into()),
            ],
            body: Some(body.as_bytes().to_vec()),
            timeout: Duration::from_secs(30),
        };
        let response = PlatformTransport(self.transport.clone())
            .execute(request)
            .map_err(error)?;
        if response.status != 200 {
            return Err(failed("Google did not accept the sign-in"));
        }
        id_token_of(&response.body)
    }
}

/// The scheme an iOS client redirects to: its id the other way round, `com.googleusercontent.apps.<id>`.
fn callback_scheme(client_id: &str) -> Option<String> {
    let id = client_id.strip_suffix(CLIENT_SUFFIX)?;
    (!id.is_empty()
        && id.len() <= 200
        && id
            .bytes()
            .all(|byte| byte.is_ascii_alphanumeric() || byte == b'-'))
    .then(|| format!("com.googleusercontent.apps.{id}"))
}

fn random_text() -> Result<String, SyncError> {
    let mut bytes = Zeroizing::new([0_u8; 32]);
    getrandom::fill(&mut *bytes).map_err(|_| failed("could not start a secure sign-in"))?;
    Ok(URL_SAFE_NO_PAD.encode(bytes.as_slice()))
}

fn authorization_url(
    client_id: &str,
    redirect: &str,
    state: &str,
    challenge: &str,
    nonce: &str,
) -> String {
    let mut url = Url::parse(AUTHORIZATION).expect("Google's authorization address parses");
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
    url.into()
}

/// The code of the address Google sent the person back to, once it is the answer to this sign-in.
fn code_of(callback: &str, redirect: &str, state: &str) -> Result<Zeroizing<String>, SyncError> {
    let url = Url::parse(callback).map_err(|_| failed("Google's answer is not an address"))?;
    let expected = Url::parse(redirect).map_err(|_| failed("invalid Google redirect"))?;
    if url.scheme() != expected.scheme() || url.path() != expected.path() {
        return Err(failed("Google's answer went to another address"));
    }
    let field = |name: &str| {
        url.query_pairs()
            .find(|(key, _)| key == name)
            .map(|(_, value)| Zeroizing::new(value.into_owned()))
    };
    if field("state").as_deref().map(String::as_str) != Some(state) {
        return Err(failed("Google's answer belongs to another sign-in"));
    }
    if let Some(problem) = field("error") {
        return Err(if problem.as_str() == "access_denied" {
            failed("cancelled")
        } else {
            failed("Google refused the sign-in")
        });
    }
    field("code")
        .filter(|code| !code.is_empty() && code.len() <= 2048)
        .ok_or_else(|| failed("Google's answer has no code"))
}

/// The ID token of Google's token answer. The account server checks it; this side does not read it.
fn id_token_of(body: &[u8]) -> Result<Zeroizing<String>, SyncError> {
    let answer: serde_json::Value =
        serde_json::from_slice(body).map_err(|_| failed("Google's answer is not JSON"))?;
    answer["id_token"]
        .as_str()
        .filter(|token| !token.is_empty() && token.len() <= 8 * 1024)
        .map(|token| Zeroizing::new(token.to_owned()))
        .ok_or_else(|| failed("Google did not return a sign-in token"))
}

#[cfg(test)]
mod tests {
    use super::*;

    const CLIENT: &str = "1234-abcd.apps.googleusercontent.com";
    const REDIRECT: &str = "com.googleusercontent.apps.1234-abcd:/oauth2redirect";

    #[test]
    fn the_scheme_is_the_client_id_the_other_way_round() {
        assert_eq!(
            callback_scheme(CLIENT).as_deref(),
            Some("com.googleusercontent.apps.1234-abcd")
        );
        for wrong in [
            "",
            ".apps.googleusercontent.com",
            "1234-abcd",
            "12/34.apps.googleusercontent.com",
            "1234.apps.googleusercontent.com.evil",
        ] {
            assert_eq!(callback_scheme(wrong), None, "{wrong}");
        }
    }

    #[test]
    fn the_address_asks_for_sign_in_only_with_the_servers_nonce() {
        let url = Url::parse(&authorization_url(
            CLIENT,
            REDIRECT,
            "state-1",
            "challenge-1",
            "nonce-1",
        ))
        .unwrap();
        let pairs: HashMap<String, String> = url.query_pairs().into_owned().collect();
        assert_eq!(url.host_str(), Some("accounts.google.com"));
        assert_eq!(pairs["scope"], "openid email profile");
        assert_eq!(pairs["nonce"], "nonce-1");
        assert_eq!(pairs["state"], "state-1");
        assert_eq!(pairs["redirect_uri"], REDIRECT);
        assert_eq!(pairs["code_challenge_method"], "S256");
        assert_eq!(pairs["code_challenge"], "challenge-1");
        assert!(!pairs.contains_key("access_type"));
    }

    #[test]
    fn only_this_sign_ins_answer_gives_its_code() {
        let back = format!("{REDIRECT}?state=state-1&code=4%2Fcode&scope=openid");
        assert_eq!(
            code_of(&back, REDIRECT, "state-1").unwrap().as_str(),
            "4/code"
        );
        // Another sign-in's state, another address, no code, or a refusal give no code.
        let wrong = [
            format!("{REDIRECT}?state=other&code=4%2Fcode"),
            "com.googleusercontent.apps.other:/oauth2redirect?state=state-1&code=x".into(),
            format!("{REDIRECT}?state=state-1"),
            format!("{REDIRECT}?state=state-1&error=access_denied"),
            "not an address".into(),
        ];
        for answer in wrong {
            assert!(code_of(&answer, REDIRECT, "state-1").is_err(), "{answer}");
        }
        assert!(matches!(
            code_of(&format!("{REDIRECT}?state=state-1&error=access_denied"), REDIRECT, "state-1"),
            Err(SyncError::Failed { reason }) if reason == "cancelled"
        ));
    }

    #[test]
    fn only_the_id_token_is_taken_from_the_answer() {
        let answer =
            br#"{"access_token":"a","id_token":"header.body.signature","expires_in":3599}"#;
        assert_eq!(
            id_token_of(answer).unwrap().as_str(),
            "header.body.signature"
        );
        assert!(id_token_of(br#"{"access_token":"a"}"#).is_err());
        assert!(id_token_of(b"<html>").is_err());
    }
}
