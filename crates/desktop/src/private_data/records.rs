use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};

use super::card::Card;
use crate::services::{google, mcp};

#[derive(Clone, Copy, PartialEq, Eq)]
pub(crate) enum RecordKind {
    Login,
    Card,
    Address,
    Google,
    Mcp,
    Note,
}

#[derive(Deserialize, Serialize)]
pub(crate) enum Record {
    Login(Login),
    Card(Card),
    Address(Address),
    Google(google::Account),
    Mcp(mcp::Server),
    Note(browser_core::AgentNote),
}

#[derive(Deserialize, Serialize)]
pub(crate) struct Login {
    pub origin: String,
    pub username: String,
    pub password: String,
    /// The verification-code setup key the site gave, as a base32 key or `otpauth://` address.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub totp: Option<String>,
    /// A different, more recent password for this same origin and username also synced.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub older_sync_version: bool,
}

#[derive(Clone, Deserialize, Serialize)]
pub(crate) struct Address {
    pub name: String,
    pub organization: String,
    pub street: String,
    pub city: String,
    pub region: String,
    pub postal: String,
    pub country: String,
    pub tel: String,
    pub email: String,
}

#[derive(Clone)]
pub(crate) struct Summary {
    pub id: String,
    pub kind: RecordKind,
    pub title: String,
    pub detail: String,
    pub tools: Vec<String>,
    pub tool_details: BTreeMap<String, mcp::ToolDetails>,
    pub enabled: bool,
    pub address: Option<Address>,
    /// For a saved sign-in: why its password is weak or reused, judged on this computer.
    pub warning: Option<String>,
    pub older_sync_version: bool,
    /// A saved sign-in that makes verification codes.
    pub code: bool,
    /// For a server reached over HTTP: its address.
    pub endpoint: Option<String>,
}

impl Record {
    pub(crate) fn kind(&self) -> RecordKind {
        match self {
            Self::Login(_) => RecordKind::Login,
            Self::Card(_) => RecordKind::Card,
            Self::Address(_) => RecordKind::Address,
            Self::Google(_) => RecordKind::Google,
            Self::Mcp(_) => RecordKind::Mcp,
            Self::Note(_) => RecordKind::Note,
        }
    }

    pub(crate) fn summary(&self, id: String) -> Summary {
        let (title, detail) = match self {
            Self::Login(login) => (login.origin.clone(), login.username.clone()),
            Self::Card(card) => (card.label(), card.expiry()),
            Self::Address(address) => (address.name.clone(), address.street.clone()),
            Self::Google(account) => (account.email.clone(), account.access_label()),
            Self::Mcp(server) => (server.name.clone(), server.status()),
            Self::Note(note) => (
                note.title.clone(),
                format!("{} characters", note.text.chars().count()),
            ),
        };
        let (tools, tool_details, enabled) = match self {
            Self::Mcp(server) => (
                server.tools.clone(),
                server.tool_details.clone(),
                server.enabled,
            ),
            _ => (Vec::new(), BTreeMap::new(), false),
        };
        let address = match self {
            Self::Address(address) => Some(address.clone()),
            _ => None,
        };
        Summary {
            id,
            kind: self.kind(),
            title,
            detail,
            tools,
            tool_details,
            enabled,
            address,
            warning: None,
            older_sync_version: matches!(self, Self::Login(login) if login.older_sync_version),
            code: matches!(self, Self::Login(login) if login.totp.is_some()),
            endpoint: match self {
                Self::Mcp(server) => server.endpoint().map(str::to_owned),
                _ => None,
            },
        }
    }

    pub(crate) fn form_values(&self, origin: &str) -> BTreeMap<String, String> {
        match self {
            Self::Login(login) if login.origin == origin => BTreeMap::from([
                ("username".into(), login.username.clone()),
                ("current-password".into(), login.password.clone()),
            ]),
            Self::Login(_) => BTreeMap::new(),
            Self::Card(card) => card.form_values(),
            Self::Address(address) => address.form_values(),
            _ => BTreeMap::new(),
        }
    }
}

impl Address {
    fn form_values(&self) -> BTreeMap<String, String> {
        let (given, family) = self.name.rsplit_once(' ').unwrap_or((&self.name, ""));
        [
            ("name", self.name.as_str()),
            ("given-name", given),
            ("family-name", family),
            ("organization", &self.organization),
            ("street-address", &self.street),
            ("address-line1", self.street.lines().next().unwrap_or("")),
            ("address-level2", &self.city),
            ("address-level1", &self.region),
            ("postal-code", &self.postal),
            ("country", &self.country),
            ("tel", &self.tel),
            ("email", &self.email),
        ]
        .into_iter()
        .filter(|(_, value)| !value.is_empty())
        .map(|(key, value)| (key.into(), value.into()))
        .collect()
    }
}

impl Drop for Login {
    fn drop(&mut self) {
        zeroize::Zeroize::zeroize(&mut self.password);
        if let Some(key) = &mut self.totp {
            zeroize::Zeroize::zeroize(key);
        }
    }
}
