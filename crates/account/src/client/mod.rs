//! [`Account`]: signing up and in, the device list, passwords and recovery. Send-tab, the event stream and sync are
//! further `impl Account` blocks in `sendtab`, `events` and `sync`.
//!
//! Every call blocks. Key derivation (Argon2id, 64 MiB) takes a second or more on a phone: call `register`, `login`,
//! `recover` and the password calls from a background thread.

mod approve;
mod entry;
mod manage;
mod pending;
mod provider;
mod session;
#[cfg(test)]
mod tests;

use std::{
    collections::VecDeque,
    sync::{Arc, Mutex, MutexGuard},
    time::{Duration, SystemTime, UNIX_EPOCH},
};

use serde::{Serialize, de::DeserializeOwned};
use serde_json::Value;

pub use approve::{Approval, ApprovalProgress, JoinRequestEntry};
pub use pending::{JoinProgress, JoinRequest};
pub use provider::{IdentityToken, PendingDevice, ProviderSignIn, Signup};

use crate::{
    api::Api,
    crypto::{
        AccountKey, DeviceKeys, KdfParams, PasswordKeys, RecoveryKey, b64_decode, b64_decode_fixed,
        b64_encode, device_key_proof, key_proof_matches, normalize_email,
    },
    error::{Error, Result},
    protocol::{
        AccountInfo, ChangePasswordRequest, DeletionStatus, DeviceList, DevicePatch,
        DeviceRegistration, IdentityEntry, LoginRequest, LoginResponse, PreloginRequest,
        PreloginResponse, ProofRequest, RecoveryBeginRequest, RecoveryBeginResponse, RecoveryBlock,
        RecoveryCompleteRequest, RefreshRequest, RefreshResponse, RegisterRequest,
        RegisterResponse, RotateRecoveryProofRequest, ServerInfo, SessionTokens,
    },
    record::random_id,
    schema::RecordIds,
    session::SessionState,
    transport::{HttpResponse, Method, Transport},
};

/// The shortest password a new account, a new password or a recovery takes (in characters).
pub const MIN_PASSWORD_CHARS: usize = 8;

/// A callback with the state to keep, or `None` when the device was signed out.
pub type StateListener = Arc<dyn Fn(Option<&SessionState>) + Send + Sync>;

/// What proves the person again before deleting the account, exporting it or making a new recovery key: the password,
/// or a fresh sign-in at an identity provider the account is linked to.
#[derive(Clone, Copy, Debug)]
pub enum Reauth<'a> {
    Password(&'a str),
    Identity(&'a IdentityToken),
}

/// How a device describes itself.
#[derive(Clone, Debug)]
pub struct DeviceInfo {
    /// What the person sees in the device list ("Robin's MacBook").
    pub name: String,
    /// `macos`, `windows`, `linux`, `ios`, `android` or `other`.
    pub platform: String,
}

/// What every entry point needs.
#[derive(Clone)]
pub struct AccountConfig {
    /// The server's address. `https`, or `http` for a server on this machine.
    pub server: String,
    pub device: DeviceInfo,
    /// The HTTP implementation; `None` takes the library's own (the `ureq` feature).
    pub transport: Option<Arc<dyn Transport>>,
    /// Told about every change of the session state (store it) and about sign-out (`None`).
    pub on_state: Option<StateListener>,
    /// The invite code of a closed beta, when the server asks for one.
    pub invite: Option<String>,
    /// Seconds since the Unix epoch; `None` reads the system clock (tests set their own).
    pub clock: Option<Arc<dyn Fn() -> u64 + Send + Sync>>,
}

impl AccountConfig {
    pub fn new(
        server: impl Into<String>,
        device_name: impl Into<String>,
        platform: impl Into<String>,
    ) -> Self {
        Self {
            server: server.into(),
            device: DeviceInfo {
                name: device_name.into(),
                platform: platform.into(),
            },
            transport: None,
            on_state: None,
            invite: None,
            clock: None,
        }
    }

    fn transport(&self) -> Result<Arc<dyn Transport>> {
        if let Some(transport) = &self.transport {
            return Ok(Arc::clone(transport));
        }
        #[cfg(feature = "ureq")]
        {
            Ok(Arc::new(crate::transport::UreqTransport::new()))
        }
        #[cfg(not(feature = "ureq"))]
        {
            Err(Error::Invalid(
                "no transport: set `AccountConfig::transport` or enable the `ureq` feature",
            ))
        }
    }

    fn clock(&self) -> Arc<dyn Fn() -> u64 + Send + Sync> {
        self.clock.clone().unwrap_or_else(|| {
            Arc::new(|| {
                SystemTime::now()
                    .duration_since(UNIX_EPOCH)
                    .map_or(0, |elapsed| elapsed.as_secs())
            })
        })
    }
}

/// What registering gives back: the signed-in account and the recovery key, to show once.
pub struct Registration {
    pub account: Account,
    /// The recovery key as the person writes it down (14 groups of four). Not stored anywhere: if it is lost,
    /// the only way to a forgotten password is gone.
    pub recovery_key: String,
}

/// One device of the account as listed by the server.
#[derive(Clone, Debug)]
pub struct DeviceEntry {
    pub id: String,
    pub name: String,
    pub platform: String,
    pub public_key: [u8; 32],
    pub created_at: u64,
    pub last_seen_at: u64,
    /// Whether this is the device asking.
    pub current: bool,
    /// Whether its public key carries a proof made with the account key. A device without one (just signed in, or
    /// a key the server swapped) is not a send-tab target.
    pub verified: bool,
}

/// A signed-in device. Cheap to clone; every clone is the same session.
#[derive(Clone)]
pub struct Account {
    pub(crate) shared: Arc<Shared>,
}

pub(crate) struct Shared {
    pub api: Api,
    pub key: AccountKey,
    pub device: DeviceKeys,
    state: Mutex<Option<SessionState>>,
    refresh_lock: Mutex<()>,
    listener: Option<StateListener>,
    pub clock: Arc<dyn Fn() -> u64 + Send + Sync>,
    /// Ids of the send-tab messages opened lately, so that a replayed one is not shown twice.
    pub seen_tabs: Mutex<VecDeque<String>>,
}

fn lock<T>(mutex: &Mutex<T>) -> MutexGuard<'_, T> {
    mutex
        .lock()
        .unwrap_or_else(|poisoned| poisoned.into_inner())
}

fn check_new_password(password: &str) -> Result<()> {
    if password.chars().count() < MIN_PASSWORD_CHARS {
        return Err(Error::Invalid("the password is too short"));
    }
    Ok(())
}

/// The protocol version this library speaks (`/v1`).
const API_VERSION: u32 = 1;

/// What the server says about itself, refused when it speaks another version or asks for key derivation outside
/// the range the protocol allows (a hostile server must not be able to ask for a cheap guess or a gigabyte).
fn server_info(api: &Api) -> Result<ServerInfo> {
    let info: ServerInfo = api.call(Method::Get, "/v1/info", None, None::<&()>)?;
    if info.api != API_VERSION {
        return Err(Error::Protocol(format!(
            "the server speaks version {} of the protocol, this app version {API_VERSION}",
            info.api
        )));
    }
    info.kdf.validate()?;
    Ok(info)
}

fn registration(
    id: &str,
    info: &DeviceInfo,
    keys: &DeviceKeys,
    proof: Option<[u8; 32]>,
) -> DeviceRegistration {
    DeviceRegistration {
        id: id.to_owned(),
        name: info.name.clone(),
        platform: info.platform.clone(),
        public_key: b64_encode(keys.public_key()),
        key_proof: proof.map(b64_encode),
    }
}

/// A short-lived access token for another service.
#[derive(Clone)]
pub struct SessionTokensView {
    pub access_token: String,
    pub expires_at: u64,
}

impl std::fmt::Debug for SessionTokensView {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("SessionTokensView")
            .field("expires_at", &self.expires_at)
            .finish_non_exhaustive()
    }
}
