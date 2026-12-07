use std::{sync::Arc, time::Duration};

use account::{
    Account, Transport,
    transport::{HttpRequest, Method, UreqTransport},
};
use serde::Deserialize;
use serde_json::{Value, json};

use super::scoped_token::ScopedToken;

const MAX_LABEL: usize = 64;
const MAX_RESPONSE: usize = 512 * 1024;

#[derive(Clone, Default, Deserialize)]
pub(crate) struct Address {
    pub(crate) verified: Option<String>,
    pub(crate) pending: Option<String>,
}

#[derive(Clone, Deserialize)]
pub(crate) struct Alias {
    pub(crate) id: String,
    pub(crate) address: String,
    pub(crate) label: String,
    pub(crate) enabled: bool,
    pub(crate) created_at: u64,
    pub(crate) forwarded: u64,
}

#[derive(Clone, Deserialize)]
pub(crate) struct List {
    pub(crate) limit: usize,
    pub(crate) address: Address,
    pub(crate) aliases: Vec<Alias>,
}

pub(crate) enum Action {
    Configure(String),
    Refresh,
    Verify(String),
    Resend,
    Create(String),
    SetEnabled(String, bool),
    Copy(String),
    Delete(String),
}

impl Action {
    pub(crate) fn parse(action: &str, value: &str) -> Option<Self> {
        match action {
            "alias-server" => Some(Self::Configure(value.into())),
            "alias-refresh" if value == "refresh" => Some(Self::Refresh),
            "alias-verify" if valid_email(value.trim()) => Some(Self::Verify(value.trim().into())),
            "alias-resend" if value == "resend" => Some(Self::Resend),
            "alias-create" => Some(Self::Create(value.into())),
            "alias-copy" if valid_id(value) => Some(Self::Copy(value.into())),
            "alias-delete" if valid_id(value) => Some(Self::Delete(value.into())),
            "alias-toggle" => {
                let (id, checked) = value.split_once(':')?;
                match (valid_id(id), checked) {
                    (true, "on") => Some(Self::SetEnabled(id.into(), true)),
                    (true, "off") => Some(Self::SetEnabled(id.into(), false)),
                    _ => None,
                }
            }
            _ => None,
        }
    }
}

pub(crate) fn effective_endpoint(value: &str) -> Option<String> {
    let value = value.trim();
    let endpoint = if value.is_empty() {
        option_env!("SID_ALIAS_URL")?
    } else {
        value
    };
    crate::app::account::server_address(endpoint)
}

pub(crate) struct Client {
    origin: String,
    transport: Arc<dyn Transport>,
    token: ScopedToken,
}

impl Client {
    pub(crate) fn new(origin: String, account: Arc<Account>) -> Self {
        Self {
            origin,
            transport: Arc::new(UreqTransport::new()),
            token: ScopedToken::new(account, "alias"),
        }
    }

    pub(crate) fn perform(&self, action: Action) -> Result<List, Error> {
        let (method, path, body) = match action {
            Action::Refresh => return self.list(),
            Action::Verify(address) => (
                Method::Put,
                "/v1/address".to_owned(),
                Some(json!({ "email": address })),
            ),
            Action::Resend => (Method::Post, "/v1/address/resend".to_owned(), None),
            Action::SetEnabled(id, enabled) => (
                Method::Patch,
                alias_path(&id)?,
                Some(json!({ "enabled": enabled })),
            ),
            Action::Delete(id) => (Method::Delete, alias_path(&id)?, None),
            Action::Create(label) => {
                self.create(&label)?;
                return self.list();
            }
            Action::Configure(_) | Action::Copy(_) => return Err(Error::Server),
        };
        self.request(method, &path, body.as_ref())?;
        self.list()
    }

    pub(crate) fn create(&self, label: &str) -> Result<Alias, Error> {
        let alias: Alias = self.json(
            Method::Post,
            "/v1/aliases",
            Some(&json!({ "label": clean_label(label)? })),
        )?;
        if !valid_id(&alias.id) || !valid_email(&alias.address) {
            return Err(Error::Server);
        }
        Ok(alias)
    }

    pub(crate) fn list(&self) -> Result<List, Error> {
        self.json(Method::Get, "/v1/aliases", None)
    }

    fn json<T: serde::de::DeserializeOwned>(
        &self,
        method: Method,
        path: &str,
        body: Option<&Value>,
    ) -> Result<T, Error> {
        let body = self.request(method, path, body)?;
        serde_json::from_slice(&body).map_err(|_| Error::Server)
    }

    fn request(&self, method: Method, path: &str, body: Option<&Value>) -> Result<Vec<u8>, Error> {
        let first = self.token.get(None).map_err(Error::account)?;
        let execute = |token: &str| {
            self.transport
                .execute(build_request(&self.origin, method, path, body, token))
                .map_err(|_| Error::Network)
        };
        let mut response = execute(&first)?;
        if response.status == 401 {
            let next = self.token.get(Some(&first)).map_err(Error::account)?;
            response = execute(&next)?;
        }
        if response.body.len() > MAX_RESPONSE {
            return Err(Error::Server);
        }
        match response.status {
            200..=299 => Ok(response.body),
            status => Err(Error::response(status, &response.body)),
        }
    }
}

fn build_request(
    origin: &str,
    method: Method,
    path: &str,
    body: Option<&Value>,
    token: &str,
) -> HttpRequest {
    let mut headers = vec![
        ("Accept".into(), "application/json".into()),
        ("Authorization".into(), format!("Bearer {token}")),
    ];
    if body.is_some() {
        headers.push(("Content-Type".into(), "application/json".into()));
    }
    HttpRequest {
        method,
        url: format!("{}{path}", origin.trim_end_matches('/')),
        headers,
        body: body.map(|value| value.to_string().into_bytes()),
        timeout: Duration::from_secs(18),
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) enum Error {
    SignedOut,
    Label,
    Address,
    Limit,
    Missing,
    NothingPending,
    Mail,
    LimitRate,
    Network,
    Server,
}

impl Error {
    fn account(error: account::Error) -> Self {
        match error {
            account::Error::SignedOut => Self::SignedOut,
            _ => Self::Network,
        }
    }

    fn response(status: u16, body: &[u8]) -> Self {
        let data: Value = serde_json::from_slice(body).unwrap_or_default();
        match (status, data.pointer("/error/code").and_then(Value::as_str)) {
            (401 | 403, _) => Self::SignedOut,
            (429, _) => Self::LimitRate,
            (_, Some("alias_limit")) => Self::Limit,
            (_, Some("invalid_label")) => Self::Label,
            (_, Some("invalid_address" | "address_loop" | "address_refused")) => Self::Address,
            (_, Some("no_such_alias")) => Self::Missing,
            (_, Some("nothing_pending")) => Self::NothingPending,
            (_, Some("mail_unavailable")) => Self::Mail,
            _ => Self::Server,
        }
    }

    pub(crate) fn message(self) -> &'static str {
        match self {
            Self::SignedOut => "Sign in to use email aliases.",
            Self::Label => "Use a label with at most 64 characters and no line breaks.",
            Self::Address => "That forwarding address could not be used.",
            Self::Limit => "You have reached the email alias limit.",
            Self::Missing => "That email alias is no longer available.",
            Self::NothingPending => "No email address is waiting for verification.",
            Self::Mail => "Could not send verification mail. Try again later.",
            Self::LimitRate => "Too many email alias requests. Try again later.",
            Self::Network => "Could not reach the email alias service.",
            Self::Server => "The email alias service did not accept the request.",
        }
    }
}

fn clean_label(label: &str) -> Result<&str, Error> {
    let label = label.trim();
    if label.chars().count() > MAX_LABEL || label.chars().any(char::is_control) {
        return Err(Error::Label);
    }
    Ok(label)
}

fn valid_id(id: &str) -> bool {
    !id.is_empty()
        && id.len() <= 96
        && id
            .bytes()
            .all(|byte| byte.is_ascii_alphanumeric() || matches!(byte, b'-' | b'_'))
}

pub(crate) fn valid_email(value: &str) -> bool {
    value.len() <= 254
        && value.is_ascii()
        && !value
            .bytes()
            .any(|byte| byte.is_ascii_control() || byte.is_ascii_whitespace())
        && value.split_once('@').is_some_and(|(name, host)| {
            !name.is_empty() && host.contains('.') && !host.contains('@')
        })
}

fn alias_path(id: &str) -> Result<String, Error> {
    valid_id(id)
        .then(|| format!("/v1/aliases/{id}"))
        .ok_or(Error::Missing)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn builds_json_request_and_keeps_the_token_in_the_header() {
        let path = alias_path("order-7").unwrap();
        let request = build_request(
            "https://mask.example.com/",
            Method::Patch,
            &path,
            Some(&json!({"enabled": false})),
            "fake-test-token",
        );
        assert_eq!(request.url, "https://mask.example.com/v1/aliases/order-7");
        assert_eq!(request.method, Method::Patch);
        assert!(
            request
                .headers
                .contains(&("Authorization".into(), "Bearer fake-test-token".into()))
        );
        assert_eq!(
            request.body.as_deref(),
            Some(br#"{"enabled":false}"#.as_slice())
        );
        assert!(alias_path("../account").is_err());
    }

    #[test]
    fn trims_labels_and_checks_the_alias_service_contract() {
        assert_eq!(clean_label("  장보기  "), Ok("장보기"));
        assert_eq!(clean_label("a\nb"), Err(Error::Label));
        assert_eq!(clean_label(&"한".repeat(65)), Err(Error::Label));
        assert_eq!(
            Error::response(409, br#"{"error":{"code":"alias_limit"}}"#),
            Error::Limit
        );
        assert!(valid_email("sample@sub.example.com"));
        assert!(!valid_email("more@than@one.example.com"));
    }
}
