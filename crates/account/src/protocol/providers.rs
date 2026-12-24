//! The JSON of signing in with an identity provider and of join requests (`sid-server/docs/federated-sign-in.md`).

use serde::{Deserialize, Serialize};

use super::{DeviceRegistration, RecoveryBlock, SessionTokens};

/// A sign-in at a provider for a nonce of the server.
#[derive(Debug, Serialize)]
pub struct IdentityProofWire<'a> {
    pub provider: &'a str,
    pub id_token: &'a str,
    pub nonce: &'a str,
    /// Sign in with Apple's authorization code: the server trades it for the token it revokes when the account goes.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub code: Option<&'a str>,
}

#[derive(Debug, Deserialize)]
pub struct NonceResponse {
    pub nonce: String,
    pub expires_at: u64,
}

#[derive(Debug, Serialize)]
pub struct ProviderSignInRequest<'a> {
    #[serde(flatten)]
    pub identity: IdentityProofWire<'a>,
    pub device: DeviceRegistration,
}

/// `status` is `account` (signed in) or `none` (the identity has no account; `signup` is a ticket to make one).
#[derive(Debug, Deserialize)]
pub struct ProviderSignInResponse {
    pub status: String,
    #[serde(default)]
    pub signup: Option<String>,
    #[serde(default)]
    pub email: Option<String>,
    #[serde(default)]
    pub account_id: Option<String>,
    #[serde(default)]
    pub device_id: Option<String>,
    #[serde(default)]
    pub enrolled: bool,
    #[serde(default)]
    pub keys: bool,
    #[serde(default)]
    pub password: bool,
    #[serde(default)]
    pub recovery: bool,
    #[serde(default)]
    pub ak_check: Option<String>,
    /// The server keeps a copy of the account key, which this device may take.
    #[serde(default)]
    pub key_copy: bool,
    #[serde(default)]
    pub session: Option<SessionTokens>,
}

#[derive(Debug, Serialize)]
pub struct TicketWire<'a> {
    pub ticket: &'a str,
}

/// `POST /v1/accounts` with a sign-up ticket and the keys this device made.
#[derive(Debug, Serialize)]
pub struct ProviderRegisterRequest<'a> {
    pub identity: TicketWire<'a>,
    pub account_id: &'a str,
    pub recovery: RecoveryBlock,
    pub ak_check: String,
    pub device: DeviceRegistration,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub invite: Option<&'a str>,
}

#[derive(Debug, Deserialize)]
pub struct ProviderRegisterResponse {
    pub account_id: String,
    pub device_id: String,
    pub session: SessionTokens,
    #[serde(default)]
    pub enrolled: bool,
}

/// The first keys of an account made on the website, or new keys when starting over.
#[derive(Debug, Serialize)]
pub struct FirstKeysRequest {
    pub recovery: RecoveryBlock,
    pub ak_check: String,
    pub key_proof: String,
}

#[derive(Debug, Serialize)]
pub struct ResetKeysRequest<'a> {
    pub identity: IdentityProofWire<'a>,
    pub recovery: RecoveryBlock,
    pub ak_check: String,
    pub key_proof: String,
}

#[derive(Debug, Serialize)]
pub struct RecoveryEnrollRequest {
    pub recovery_auth: String,
}

#[derive(Debug, Deserialize)]
pub struct RecoveryEnrollResponse {
    pub wrapped_ak: String,
    #[serde(default)]
    pub ak_check: Option<String>,
    #[serde(default)]
    pub email: Option<String>,
}

/// The copy of the account key the server keeps for an account without end-to-end encryption
/// (`sid-server/docs/federated-sign-in.md` 4.12). Not `Debug`: it holds the key.
#[derive(Serialize)]
pub struct KeyCopyRequest<'a> {
    pub key: &'a str,
    pub ak_check: String,
}

#[derive(Deserialize)]
pub struct KeyCopyResponse {
    pub key: String,
    pub ak_check: String,
}

/// What re-proves the person before a sensitive change: the password's `auth_key` or a fresh provider sign-in.
#[derive(Debug, Default, Serialize)]
pub struct ProofRequest<'a> {
    #[serde(skip_serializing_if = "Option::is_none")]
    pub auth_key: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub identity: Option<IdentityProofWire<'a>>,
}

#[derive(Debug, Serialize)]
pub struct RotateRecoveryProofRequest<'a> {
    #[serde(flatten)]
    pub proof: ProofRequest<'a>,
    pub recovery: RecoveryBlock,
}

/// One identity an account signs in with.
#[derive(Debug, Clone, Deserialize)]
pub struct IdentityEntry {
    pub id: String,
    pub provider: String,
    #[serde(default)]
    pub email: Option<String>,
    pub created_at: u64,
}

/// A deletion of the account that waits: for an enrolled device's confirmation (`confirm`) or until `due_at`
/// (`scheduled`); `none` when there is no request.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
pub struct DeletionStatus {
    pub status: String,
    #[serde(default)]
    pub requested_at: u64,
    #[serde(default)]
    pub due_at: Option<u64>,
    #[serde(default)]
    pub expires_at: u64,
}

#[derive(Debug, Serialize)]
pub struct JoinAskRequest {
    pub commitment: String,
}

#[derive(Debug, Deserialize)]
pub struct JoinAskResponse {
    pub id: String,
    pub created_at: u64,
    pub expires_at: u64,
}

#[derive(Debug, Clone, Deserialize)]
pub struct JoinDeviceWire {
    pub id: String,
    pub name: String,
    pub platform: String,
    pub public_key: String,
}

/// A join request as the server shows it to the caller.
#[derive(Debug, Clone, Deserialize)]
pub struct JoinWire {
    pub id: String,
    pub state: String,
    pub stage: u8,
    pub created_at: u64,
    pub expires_at: u64,
    pub commitment: String,
    #[serde(default)]
    pub approver: Option<String>,
    #[serde(default)]
    pub device: Option<JoinDeviceWire>,
    #[serde(default)]
    pub approver_key: Option<String>,
    #[serde(default)]
    pub approver_nonce: Option<String>,
    #[serde(default)]
    pub requester_nonce: Option<String>,
    #[serde(default)]
    pub sealed: Option<String>,
    #[serde(default)]
    pub key_proof: Option<String>,
}

#[derive(Debug, Deserialize)]
pub struct JoinList {
    pub requests: Vec<JoinWire>,
}

#[derive(Debug, Serialize)]
pub struct ApproverNonceRequest {
    pub nonce: String,
    pub public_key: String,
}

#[derive(Debug, Serialize)]
pub struct RevealRequest {
    pub nonce: String,
}

#[derive(Debug, Serialize)]
pub struct GrantRequest {
    pub sealed: String,
    pub key_proof: String,
}
