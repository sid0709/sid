//! Accounts, encrypted open-tab snapshots and authenticated send-tab on mobile. The app owns
//! networking and credential storage. Every public method that can block is documented here.

mod api;
mod apple;
mod approvals;
mod google;
mod internals;
mod joining;
mod library;
mod platform;
mod provider;
#[cfg(test)]
mod provider_tests;
mod vault;

use std::{
    collections::HashMap,
    sync::{
        Arc, Mutex, MutexGuard,
        atomic::{AtomicBool, Ordering},
    },
    time::{SystemTime, UNIX_EPOCH},
};

use account::{
    Account, AccountConfig, Collection, Error, ErrorKind, SessionState, SyncEngine,
    schema::{RemoteTab, Schema, TabsRecord},
    sendtab::ReceivedTab,
    sync::MemoryStore,
    transport::{HttpRequest, HttpResponse, HttpStream, Transport},
};
use url::{Host, Url};
use zeroize::Zeroizing;

use super::{MobileDevice, MobileRemoteTab, SyncError, SyncProvider, sync_enabled};
use platform::{
    PlatformTransport, error, failed, invite_code, lock, now_ms, push_token, safe_title,
    server_address, valid_page,
};

#[derive(uniffi::Record)]
pub struct MobileAccountRequest {
    pub method: String,
    pub url: String,
    pub headers: HashMap<String, String>,
    pub body: Vec<u8>,
    pub timeout_seconds: u32,
}

#[derive(uniffi::Record)]
pub struct MobileAccountEventRequest {
    pub url: String,
    pub authorization: String,
    pub timeout_seconds: u32,
}

#[derive(uniffi::Record)]
pub struct MobileAccountResponse {
    pub status: u16,
    pub headers: HashMap<String, String>,
    pub body: Vec<u8>,
}

/// A blocking request over the platform's TLS stack. Implementations use a private HTTP client
/// with redirects and cookies disabled, and return the status for all HTTP responses.
#[uniffi::export(with_foreign)]
pub trait MobileAccountTransport: Send + Sync {
    fn request(&self, request: MobileAccountRequest) -> Result<MobileAccountResponse, SyncError>;
}

/// The platform's Keychain / encrypted setting. Empty bytes remove a stored session.
#[uniffi::export(with_foreign)]
pub trait MobileAccountSecrets: Send + Sync {
    fn load(&self) -> Result<Vec<u8>, SyncError>;
    fn save(&self, bytes: Vec<u8>) -> Result<(), SyncError>;
}

#[derive(Clone, Default, uniffi::Record)]
pub struct MobileAccountView {
    pub email: Option<String>,
    pub server: Option<String>,
}

#[derive(uniffi::Record)]
pub struct MobileOpenTab {
    pub title: String,
    pub address: String,
}

#[derive(uniffi::Record)]
pub struct MobileInboxTab {
    pub id: String,
    pub title: String,
    pub address: String,
    /// Seconds since the Unix epoch.
    pub sent_at: u64,
}

#[derive(uniffi::Object)]
pub struct MobileAccount {
    transport: Arc<dyn MobileAccountTransport>,
    secrets: Arc<dyn MobileAccountSecrets>,
    device_name: String,
    platform: String,
    session: Mutex<Option<Device>>,
    projection: Mutex<Projection>,
    credential_failed: Arc<AtomicBool>,
    /// A Google sign-in between `google_begin` and `google_finish`.
    google: Mutex<Option<google::GoogleAttempt>>,
    /// A Sign in with Apple between `apple_begin` and its finish.
    apple: Mutex<Option<apple::AppleAttempt>>,
    /// What a provider sign-in left to do: the offer to make an account, or the wait for the key.
    flow: Mutex<joining::Flow>,
    /// Other devices' requests this device is answering, by request id.
    approvals: Mutex<HashMap<String, account::Approval>>,
}

#[derive(Default)]
struct Projection {
    account: MobileAccountView,
    devices: Vec<MobileDevice>,
    tabs: Vec<MobileRemoteTab>,
}

struct Device {
    sync: SyncEngine<MemoryStore>,
    published: Option<Vec<RemoteTab>>,
    inbox: Vec<ReceivedTab>,
}
