mod calendar;
pub(crate) mod sheets;
mod data;
mod identity;
pub(super) mod loopback;

pub(crate) use identity::{IdentitySignIn, available as sign_in_available};

use std::{
    sync::atomic::{AtomicBool, Ordering},
    time::{SystemTime, UNIX_EPOCH},
};

use base64::{Engine, engine::general_purpose::URL_SAFE_NO_PAD};
use ring::digest::{SHA256, digest};
use serde::{Deserialize, Serialize};
use serde_json::Value;
use zeroize::{Zeroize, Zeroizing};

use super::http;

const AUTHORIZATION: &str = "https://accounts.google.com/o/oauth2/v2/auth";
const TOKEN: &str = "https://oauth2.googleapis.com/token";
const USER_INFO: &str = "https://openidconnect.googleapis.com/v1/userinfo";
const REVOKE: &str = "https://oauth2.googleapis.com/revoke";
const SHEETS: &str = "https://www.googleapis.com/auth/drive.file";
const GMAIL: &str = "https://www.googleapis.com/auth/gmail.readonly";
const CALENDAR: &str = "https://www.googleapis.com/auth/calendar.readonly";

#[derive(Deserialize, Serialize)]
pub(crate) struct Account {
    pub(crate) email: String,
    tokens: Tokens,
}

#[derive(Deserialize, Serialize)]
struct Tokens {
    access: String,
    refresh: Option<String>,
    expires: u64,
    scope: String,
}

impl Drop for Tokens {
    fn drop(&mut self) {
        self.access.zeroize();
        self.refresh.zeroize();
    }
}

impl Account {
    pub(crate) fn access_label(&self) -> String {
        [("Gmail", GMAIL), ("Calendar", CALENDAR), ("Sheets", SHEETS)]
            .into_iter()
            .filter(|(_, scope)| self.has_scope(scope))
            .map(|(label, _)| label)
            .collect::<Vec<_>>()
            .join(" · ")
    }

    fn has_scope(&self, scope: &str) -> bool {
        self.tokens
            .scope
            .split_ascii_whitespace()
            .any(|item| item == scope)
    }

    fn renew(&mut self) -> Result<(), String> {
        if self.tokens.expires > now() + 30 {
            return Ok(());
        }
        let client = Client::configured()?;
        let refresh = self
            .tokens
            .refresh
            .as_deref()
            .ok_or("Reconnect Google to renew access.")?;
        let response = client
            .tokens(&[("grant_type", "refresh_token"), ("refresh_token", refresh)])
            .map_err(|_| "Could not renew Google access. Reconnect the account and try again.")?;
        self.tokens = tokens(&response, Some(&self.tokens))?;
        Ok(())
    }

    pub(crate) fn revoke(&self) -> Result<(), String> {
        let token = self
            .tokens
            .refresh
            .as_deref()
            .unwrap_or(&self.tokens.access);
        // Revocation returns an empty or JSON response.
        let response = http::agent()
            .post(REVOKE)
            .header("Content-Type", "application/x-www-form-urlencoded")
            .send(
                zeroize::Zeroizing::new(
                    url::form_urlencoded::Serializer::new(String::new())
                        .append_pair("token", token)
                        .finish(),
                )
                .as_bytes(),
            );
        response.map(|_| ()).map_err(http::network)
    }
}

struct Client {
    id: String,
    secret: Zeroizing<String>,
}

/// The Google desktop OAuth client's id and secret, taken as a pair from one place so the two always belong to the same
/// client: the environment Sid runs in (development, or someone using their own client), else the pair built into this
/// copy of Sid (`packaging/release.py` hands the release runner's `SID_GOOGLE_CLIENT_ID` and `SID_GOOGLE_CLIENT_SECRET`
/// to the compiler, so a Sid opened from Finder can connect). Google assumes a desktop app cannot keep its client secret,
/// which is why the secret may ship inside the app.
fn pair(
    running: (Option<String>, Option<String>),
    built: (Option<&str>, Option<&str>),
) -> Option<(String, String)> {
    let both = |id: Option<&str>, secret: Option<&str>| {
        let clean = |value: Option<&str>| {
            value
                .map(str::trim)
                .filter(|value| !value.is_empty())
                .map(str::to_owned)
        };
        Some((clean(id)?, clean(secret)?))
    };
    both(running.0.as_deref(), running.1.as_deref()).or_else(|| both(built.0, built.1))
}

impl Client {
    fn configured() -> Result<Self, String> {
        let read = |key: &str| std::env::var(key).ok();
        let Some((id, secret)) = pair(
            (
                read("SID_GOOGLE_CLIENT_ID"),
                read("SID_GOOGLE_CLIENT_SECRET"),
            ),
            (
                option_env!("SID_GOOGLE_CLIENT_ID"),
                option_env!("SID_GOOGLE_CLIENT_SECRET"),
            ),
        ) else {
            return Err("Configure SID_GOOGLE_CLIENT_ID and SID_GOOGLE_CLIENT_SECRET for a Google desktop OAuth client.".into());
        };
        Ok(Self {
            id,
            secret: Zeroizing::new(secret),
        })
    }

    fn tokens(&self, fields: &[(&str, &str)]) -> Result<Value, String> {
        let mut form = fields.to_vec();
        form.extend([
            ("client_id", self.id.as_str()),
            ("client_secret", self.secret.as_str()),
        ]);
        http::post_form(TOKEN, &form)
    }
}

pub(crate) struct SignIn {
    client: Client,
    callback: loopback::Callback,
    verifier: Zeroizing<String>,
    state: String,
    pub(crate) url: String,
}

impl SignIn {
    pub(crate) fn begin(gmail: bool, calendar: bool, sheets: bool) -> Result<Self, String> {
        let client = Client::configured()?;
        let callback = loopback::Callback::bind()?;
        let state = random_text()?;
        let verifier = Zeroizing::new(random_text()?);
        let challenge = URL_SAFE_NO_PAD.encode(digest(&SHA256, verifier.as_bytes()));
        let mut scopes = vec!["openid", "email"];
        if gmail {
            scopes.push(GMAIL);
        }
        if calendar {
            scopes.push(CALENDAR);
        }
        if sheets {
            scopes.push(SHEETS);
        }
        let mut url = url::Url::parse(AUTHORIZATION)
            .map_err(|_| "Google's authorization address is invalid.")?;
        url.query_pairs_mut().extend_pairs([
            ("client_id", client.id.as_str()),
            ("redirect_uri", &callback.url),
            ("response_type", "code"),
            ("scope", &scopes.join(" ")),
            ("state", &state),
            ("code_challenge_method", "S256"),
            ("code_challenge", &challenge),
            ("access_type", "offline"),
            ("prompt", "consent"),
        ]);
        Ok(Self {
            client,
            callback,
            verifier,
            state,
            url: url.into(),
        })
    }

    pub(crate) fn finish(self, cancelled: &AtomicBool) -> Result<Account, String> {
        let code = Zeroizing::new(self.callback.wait(&self.state, cancelled)?);
        let response = self.client.tokens(&[
            ("grant_type", "authorization_code"),
            ("code", &code),
            ("redirect_uri", &self.callback.url),
            ("code_verifier", &self.verifier),
        ])?;
        let tokens = tokens(&response, None)?;
        let user = http::get_json(USER_INFO, &tokens.access)?;
        let email = user["email"]
            .as_str()
            .filter(|_| user["email_verified"].as_bool() == Some(true))
            .filter(|email| !email.is_empty())
            .ok_or("Google did not return a verified email address.")?;
        if cancelled.load(Ordering::Relaxed) {
            return Err("Sign-in canceled.".into());
        }
        Ok(Account {
            email: email.into(),
            tokens,
        })
    }
}

fn tokens(body: &Value, previous: Option<&Tokens>) -> Result<Tokens, String> {
    let access = body["access_token"]
        .as_str()
        .filter(|value| !value.is_empty())
        .ok_or("Google did not issue an access token.")?;
    let refresh = body["refresh_token"]
        .as_str()
        .filter(|value| !value.is_empty())
        .or_else(|| previous?.refresh.as_deref());
    let scope = body["scope"]
        .as_str()
        .or_else(|| previous.map(|tokens| tokens.scope.as_str()))
        .unwrap_or("");
    let expires = now().saturating_add(body["expires_in"].as_u64().unwrap_or(3600));
    Ok(Tokens {
        access: access.into(),
        refresh: refresh.map(str::to_owned),
        expires,
        scope: scope.into(),
    })
}

fn random_text() -> Result<String, String> {
    let mut bytes = Zeroizing::new([0; 32]);
    getrandom::fill(&mut *bytes).map_err(|_| "Could not start a secure sign-in.")?;
    Ok(URL_SAFE_NO_PAD.encode(bytes.as_slice()))
}

fn now() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
        .as_secs()
}

#[cfg(test)]
mod tests {
    use super::pair;

    fn running(id: Option<&str>, secret: Option<&str>) -> (Option<String>, Option<String>) {
        (id.map(str::to_owned), secret.map(str::to_owned))
    }

    fn client(id: &str, secret: &str) -> Option<(String, String)> {
        Some((id.to_owned(), secret.to_owned()))
    }

    #[test]
    fn the_environment_wins_over_the_built_in_client() {
        let found = pair(
            running(Some("dev-id"), Some("dev-secret")),
            (Some("built-id"), Some("built-secret")),
        );
        assert_eq!(found, client("dev-id", "dev-secret"));
    }

    #[test]
    fn a_build_without_the_environment_uses_its_own_client() {
        let found = pair(
            running(None, None),
            (Some("built-id"), Some("built-secret")),
        );
        assert_eq!(found, client("built-id", "built-secret"));
    }

    #[test]
    fn half_an_environment_is_not_mixed_with_the_built_in_client() {
        let found = pair(
            running(Some("dev-id"), None),
            (Some("built-id"), Some("built-secret")),
        );
        assert_eq!(found, client("built-id", "built-secret"));
        assert_eq!(
            pair(
                running(Some("dev-id"), Some("  ")),
                (Some("built-id"), None)
            ),
            None
        );
    }

    #[test]
    fn values_are_trimmed_and_blank_ones_count_as_missing() {
        let found = pair(
            running(None, None),
            (Some(" built-id\n"), Some(" built-secret ")),
        );
        assert_eq!(found, client("built-id", "built-secret"));
        assert_eq!(
            pair(running(Some(" "), Some(" ")), (Some(""), Some(""))),
            None
        );
        assert_eq!(pair(running(None, None), (None, None)), None);
    }
}
