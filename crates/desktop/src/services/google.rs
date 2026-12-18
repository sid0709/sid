//! Google: Sid account sign-in with Google (`identity.rs`), the listener a sign-in's code comes back
//! to (`loopback.rs`), and what is left of the accounts once connected with OAuth for Gmail,
//! Calendar and Sheets. Google's apps are read with the browser's own sign-in now
//! (docs/connected-apps.md §8): such an account is only read, to be revoked and forgotten
//! (`retire`).

mod identity;
pub(super) mod loopback;

pub(crate) use identity::{IdentitySignIn, available as sign_in_available};

use base64::{Engine, engine::general_purpose::URL_SAFE_NO_PAD};
use serde::{Deserialize, Serialize};
use serde_json::Value;
use zeroize::{Zeroize, Zeroizing};

use super::http;
use crate::private_data::{Change, Record, RecordKind, Store};

const AUTHORIZATION: &str = "https://accounts.google.com/o/oauth2/v2/auth";
const TOKEN: &str = "https://oauth2.googleapis.com/token";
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

/// A Google desktop OAuth client's id and secret (the sign-in client of `identity.rs`), taken as a pair from one place so
/// the two always belong to the same client: the environment Sid runs in (development, or someone using their own
/// client), else the pair built into this copy of Sid (`packaging/release.py` hands the release runner's pair to the
/// compiler, so a Sid opened from Finder can sign in). Google assumes a desktop app cannot keep its client secret, which
/// is why the secret may ship inside the app.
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
    fn tokens(&self, fields: &[(&str, &str)]) -> Result<Value, String> {
        let mut form = fields.to_vec();
        form.extend([
            ("client_id", self.id.as_str()),
            ("client_secret", self.secret.as_str()),
        ]);
        http::post_form(TOKEN, &form)
    }
}

fn random_text() -> Result<String, String> {
    let mut bytes = Zeroizing::new([0; 32]);
    getrandom::fill(&mut *bytes).map_err(|_| "Could not start a secure sign-in.")?;
    Ok(URL_SAFE_NO_PAD.encode(bytes.as_slice()))
}

/// Revokes at Google, where it can, the grant of every account connected with OAuth, and forgets
/// the account: how many there were.
pub(crate) fn retire(store: &Store) -> Result<usize, String> {
    let mut retired = 0;
    for summary in store
        .summaries()?
        .into_iter()
        .filter(|summary| summary.kind == RecordKind::Google)
    {
        if let Some(Record::Google(account)) = store.entry(&summary.id)? {
            // Forgotten whatever Google answers: Sid no longer uses the grant.
            let _ = account.revoke();
        }
        store.update(Change::Delete {
            id: summary.id,
            kind: RecordKind::Google,
        })?;
        retired += 1;
    }
    Ok(retired)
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
