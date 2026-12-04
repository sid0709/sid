mod data;
mod loopback;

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
        [("Gmail", GMAIL), ("Calendar", CALENDAR)]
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

impl Client {
    fn configured() -> Result<Self, String> {
        let read = |key| {
            std::env::var(key)
                .ok()
                .filter(|value| !value.trim().is_empty())
        };
        let (Some(id), Some(secret)) = (
            read("SID_GOOGLE_CLIENT_ID"),
            read("SID_GOOGLE_CLIENT_SECRET"),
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
    pub(crate) fn begin(gmail: bool, calendar: bool) -> Result<Self, String> {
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
