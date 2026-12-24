//! The JSON of the protocol (`sid-server/docs/protocol.md`): requests, answers and the collection names. Readers
//! ignore fields they do not know, so the server may add fields without breaking an older client.

use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};

use crate::crypto::KdfParams;

/// The synced collections (protocol 7.1). `Collections` and `Annotations` are reserved for features to come.
/// `SiteIcons` holds the icons of bookmarked sites, beside `Bookmarks`.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Collection {
    Bookmarks,
    History,
    Passwords,
    Autofill,
    Settings,
    Tabs,
    Extensions,
    ReadingList,
    Collections,
    Annotations,
    SiteIcons,
}

impl Collection {
    /// Every collection, in the order the engine syncs them.
    pub const ALL: [Collection; 11] = [
        Self::Settings,
        Self::Bookmarks,
        Self::ReadingList,
        Self::Passwords,
        Self::Autofill,
        Self::Extensions,
        Self::Tabs,
        Self::History,
        Self::Collections,
        Self::Annotations,
        Self::SiteIcons,
    ];

    /// The name on the wire and in key derivation.
    pub fn name(self) -> &'static str {
        match self {
            Self::Bookmarks => "bookmarks",
            Self::History => "history",
            Self::Passwords => "passwords",
            Self::Autofill => "autofill",
            Self::Settings => "settings",
            Self::Tabs => "tabs",
            Self::Extensions => "extensions",
            Self::ReadingList => "reading_list",
            Self::Collections => "collections",
            Self::Annotations => "annotations",
            Self::SiteIcons => "site_icons",
        }
    }

    /// The collection a wire name stands for.
    pub fn from_name(name: &str) -> Option<Self> {
        Self::ALL
            .into_iter()
            .find(|collection| collection.name() == name)
    }
}

mod providers;

pub use providers::*;

/// How a device describes itself when it signs in.
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct DeviceRegistration {
    pub id: String,
    pub name: String,
    pub platform: String,
    pub public_key: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub key_proof: Option<String>,
}

/// The tokens a sign-in gives (protocol 5).
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct SessionTokens {
    pub access_token: String,
    pub access_expires_at: u64,
    pub refresh_token: String,
    pub refresh_expires_at: u64,
    #[serde(default)]
    pub scopes: Vec<String>,
}

#[derive(Debug, Serialize, Deserialize)]
pub struct RecoveryBlock {
    pub auth: String,
    pub wrapped_ak: String,
}

#[derive(Debug, Serialize)]
pub struct RegisterRequest<'a> {
    pub email: &'a str,
    pub auth_key: String,
    pub kdf: &'a KdfParams,
    pub wrapped_ak: String,
    pub recovery: RecoveryBlock,
    pub device: DeviceRegistration,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub invite: Option<&'a str>,
}

#[derive(Debug, Deserialize)]
pub struct RegisterResponse {
    pub account_id: String,
    pub device_id: String,
    pub session: SessionTokens,
    #[serde(default)]
    pub email_verification: String,
}

#[derive(Debug, Serialize)]
pub struct PreloginRequest<'a> {
    pub email: &'a str,
}

#[derive(Debug, Deserialize)]
pub struct PreloginResponse {
    pub kdf: KdfParams,
}

#[derive(Debug, Serialize)]
pub struct LoginRequest<'a> {
    pub email: &'a str,
    pub auth_key: String,
    pub device: DeviceRegistration,
}

#[derive(Debug, Deserialize)]
pub struct LoginResponse {
    pub account_id: String,
    pub device_id: String,
    pub session: SessionTokens,
    pub email: String,
    pub kdf: KdfParams,
    pub wrapped_ak: String,
    #[serde(default)]
    pub verified: bool,
    #[serde(default)]
    pub new_device: bool,
}

#[derive(Debug, Serialize)]
pub struct RefreshRequest<'a> {
    pub refresh_token: &'a str,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub scopes: Option<&'a [String]>,
}

#[derive(Debug, Deserialize)]
pub struct RefreshResponse {
    pub session: SessionTokens,
}

#[derive(Debug, Serialize)]
pub struct ChangePasswordRequest<'a> {
    pub auth_key: String,
    pub new_auth_key: String,
    pub kdf: &'a KdfParams,
    pub wrapped_ak: String,
}

#[derive(Debug, Serialize)]
pub struct RecoveryBeginRequest<'a> {
    pub email: &'a str,
    pub recovery_auth: String,
}

#[derive(Debug, Deserialize)]
pub struct RecoveryBeginResponse {
    pub recovery_session: String,
    pub wrapped_ak: String,
    #[serde(default)]
    pub expires_at: u64,
}

#[derive(Debug, Serialize)]
pub struct RecoveryCompleteRequest<'a> {
    pub recovery_session: &'a str,
    pub new_auth_key: String,
    pub kdf: &'a KdfParams,
    pub wrapped_ak: String,
    pub device: DeviceRegistration,
}

#[derive(Debug, Serialize)]
pub struct RotateRecoveryRequest {
    pub auth_key: String,
    pub recovery: RecoveryBlock,
}

#[derive(Debug, Serialize)]
pub struct ReauthRequest {
    pub auth_key: String,
}

#[derive(Debug, Clone, Deserialize)]
pub struct Quota {
    pub used: u64,
    pub limit: u64,
}

#[derive(Debug, Clone, Deserialize)]
pub struct AccountInfo {
    pub id: String,
    /// The address; an account made with an identity provider that gave none has none.
    #[serde(default)]
    pub email: Option<String>,
    pub created_at: u64,
    #[serde(default)]
    pub verified: bool,
    /// The password's key derivation; none when the account has no password.
    #[serde(default)]
    pub kdf: Option<KdfParams>,
    pub quota: Quota,
    #[serde(default)]
    pub devices: u32,
    /// Whether the account has a password, and keys (a website sign-up has none until a device makes them).
    #[serde(default = "yes")]
    pub password: bool,
    #[serde(default = "yes")]
    pub keys: bool,
    /// Whether this device holds the account key.
    #[serde(default = "yes")]
    pub enrolled: bool,
    /// Whether the server keeps a copy of the account key (end-to-end encryption off); none from a server that
    /// keeps none for anyone.
    #[serde(default)]
    pub key_copy: Option<bool>,
    /// The identity providers the account signs in with.
    #[serde(default)]
    pub identities: Vec<IdentityEntry>,
    /// A deletion of the account that waits for a confirmation or its time.
    #[serde(default)]
    pub deletion: Option<DeletionStatus>,
}

fn yes() -> bool {
    true
}

/// What `GET /v1/info` says about the server.
#[derive(Debug, Clone, Deserialize)]
pub struct ServerInfo {
    pub api: u32,
    #[serde(default)]
    pub time: u64,
    #[serde(default)]
    pub registration: String,
    #[serde(default)]
    pub email_verification: String,
    pub kdf: KdfParams,
    #[serde(default)]
    pub collections: Vec<String>,
    #[serde(default)]
    pub push: Vec<String>,
    /// The identity providers this server signs in with (`google`).
    #[serde(default)]
    pub providers: Vec<String>,
    /// Whether sign-up needs an invite code.
    #[serde(default)]
    pub invite: bool,
}

#[derive(Debug, Clone, Deserialize)]
pub struct DeviceEntryWire {
    pub id: String,
    pub name: String,
    pub platform: String,
    pub public_key: String,
    #[serde(default)]
    pub key_proof: Option<String>,
    pub created_at: u64,
    #[serde(default)]
    pub last_seen_at: u64,
    #[serde(default)]
    pub current: bool,
}

#[derive(Debug, Deserialize)]
pub struct DeviceList {
    pub devices: Vec<DeviceEntryWire>,
}

#[derive(Debug, Serialize)]
pub struct DevicePatch<'a> {
    #[serde(skip_serializing_if = "Option::is_none")]
    pub name: Option<&'a str>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub key_proof: Option<&'a str>,
}

/// A record as it travels (protocol 7.2).
#[derive(Clone, Debug, Serialize, Deserialize, PartialEq, Eq)]
pub struct WireRecord {
    pub id: String,
    pub updated_at: u64,
    #[serde(default)]
    pub device: String,
    #[serde(default)]
    pub deleted: bool,
    pub schema: u16,
    #[serde(default)]
    pub payload: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub seq: Option<u64>,
}

/// Why a pull starts again from the beginning (protocol 7.4).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ResetReason {
    /// The collection was erased on the server: upload everything again.
    Wipe,
    /// Tombstones were pruned past this device's cursor: what the server no longer lists was deleted elsewhere.
    Horizon,
}

#[derive(Debug, Deserialize)]
pub struct PullResponse {
    pub records: Vec<WireRecord>,
    pub next: u64,
    #[serde(default)]
    pub more: bool,
    #[serde(default)]
    pub head: u64,
    #[serde(default)]
    pub epoch: u64,
    #[serde(default)]
    pub reset: Option<ResetReason>,
}

#[derive(Debug, Serialize)]
pub struct PushRequest<'a> {
    pub records: &'a [WireRecord],
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum PushStatus {
    Applied,
    Stale,
    Rejected,
}

#[derive(Clone, Debug, Deserialize)]
pub struct PushResult {
    pub id: String,
    pub status: PushStatus,
    #[serde(default)]
    pub seq: Option<u64>,
    #[serde(default)]
    pub error: Option<String>,
}

#[derive(Debug, Deserialize)]
pub struct PushResponse {
    pub results: Vec<PushResult>,
    #[serde(default)]
    pub head: u64,
    #[serde(default)]
    pub epoch: u64,
    #[serde(default)]
    pub used: u64,
    #[serde(default)]
    pub quota: u64,
}

#[derive(Debug, Clone, Deserialize)]
pub struct HeadWire {
    pub head: u64,
    #[serde(default)]
    pub epoch: u64,
}

#[derive(Debug, Deserialize)]
pub struct HeadsResponse {
    pub collections: BTreeMap<String, HeadWire>,
    #[serde(default)]
    pub usage: Option<Quota>,
}

#[derive(Debug, Serialize)]
pub struct InboxPost<'a> {
    pub payload: &'a str,
}

#[derive(Debug, Deserialize)]
pub struct InboxPosted {
    pub id: String,
    #[serde(default)]
    pub seq: u64,
}

#[derive(Debug, Clone, Deserialize)]
pub struct InboxEntryWire {
    pub id: String,
    pub seq: u64,
    pub from: String,
    #[serde(default)]
    pub created_at: u64,
    pub payload: String,
}

#[derive(Debug, Deserialize)]
pub struct InboxList {
    pub messages: Vec<InboxEntryWire>,
    #[serde(default)]
    pub next: u64,
    #[serde(default)]
    pub more: bool,
}

/// The body of every error answer.
#[derive(Debug, Deserialize)]
pub struct ErrorEnvelope {
    pub error: ErrorBody,
}

#[derive(Debug, Deserialize)]
pub struct ErrorBody {
    pub code: String,
    #[serde(default)]
    pub message: String,
    #[serde(default)]
    pub retry_after: Option<u64>,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn collection_names_round_trip_and_match_the_protocol() {
        let names: Vec<&str> = Collection::ALL.iter().map(|c| c.name()).collect();
        assert_eq!(
            names,
            [
                "settings",
                "bookmarks",
                "reading_list",
                "passwords",
                "autofill",
                "extensions",
                "tabs",
                "history",
                "collections",
                "annotations",
                "site_icons"
            ]
        );
        for collection in Collection::ALL {
            assert_eq!(Collection::from_name(collection.name()), Some(collection));
            assert_eq!(
                serde_json::to_string(&collection).unwrap(),
                format!("\"{}\"", collection.name())
            );
        }
        assert_eq!(Collection::from_name("cards"), None);
    }

    #[test]
    fn unknown_fields_in_answers_are_ignored() {
        let pull: PullResponse = serde_json::from_str(
            r#"{"records":[{"id":"a","updated_at":5,"schema":1,"payload":"x","seq":3,"extra":true}],
                "next":3,"more":false,"head":3,"epoch":0,"reset":null,"future":1}"#,
        )
        .unwrap();
        assert_eq!(pull.records[0].seq, Some(3));
        assert_eq!(pull.reset, None);
        let reset: PullResponse =
            serde_json::from_str(r#"{"records":[],"next":0,"reset":"horizon"}"#).unwrap();
        assert_eq!(reset.reset, Some(ResetReason::Horizon));
    }
}
