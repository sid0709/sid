//! Accounts, encrypted open-tab snapshots and authenticated send-tab on mobile. The app owns
//! networking and credential storage. Every public method that can block is documented here.

mod library;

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

#[uniffi::export]
impl MobileAccount {
    #[uniffi::constructor]
    pub fn new(
        transport: Arc<dyn MobileAccountTransport>,
        secrets: Arc<dyn MobileAccountSecrets>,
        device_name: String,
        platform: String,
    ) -> Self {
        Self {
            transport,
            secrets,
            device_name: device_name
                .chars()
                .filter(|c| !c.is_control())
                .take(60)
                .collect(),
            platform,
            session: Mutex::default(),
            projection: Mutex::default(),
            credential_failed: Arc::new(AtomicBool::new(false)),
        }
    }

    /// Only copies the most recently published view. Safe to read on the UI thread.
    pub fn view(&self) -> MobileAccountView {
        lock(&self.projection).account.clone()
    }

    /// Reads the OS credential store. Call off the UI thread.
    pub fn resume(&self) -> Result<(), SyncError> {
        self.ensure_enabled()?;
        let mut guard = lock(&self.session);
        if guard.is_some() {
            return Ok(());
        }
        let raw = Zeroizing::new(self.secrets.load()?);
        if raw.is_empty() {
            return Ok(());
        }
        let session: SessionState =
            serde_json::from_slice(&raw).map_err(|_| SyncError::Unavailable)?;
        let config = self.config(&session.server)?;
        let account = Account::resume(config, session).map_err(error)?;
        self.install(&mut guard, account)
    }

    /// Derives the login key and contacts the configured server. Call off the UI thread.
    pub fn sign_in(
        &self,
        server: String,
        email: String,
        password: String,
    ) -> Result<(), SyncError> {
        let password = Zeroizing::new(password);
        self.authenticate(&server, |config| {
            Account::login(config, &email, &password).map(|account| (account, ()))
        })
    }

    /// Creates an account. Returns a recovery key to show once. Call off the UI thread.
    pub fn register(
        &self,
        server: String,
        email: String,
        password: String,
    ) -> Result<String, SyncError> {
        let password = Zeroizing::new(password);
        self.authenticate(&server, |config| {
            Account::register(config, &email, &password)
                .map(|result| (result.account, result.recovery_key))
        })
    }

    /// Resets a password with a recovery key. Call off the UI thread.
    pub fn recover(
        &self,
        server: String,
        email: String,
        recovery_key: String,
        password: String,
    ) -> Result<(), SyncError> {
        let password = Zeroizing::new(password);
        let recovery_key = Zeroizing::new(recovery_key);
        self.authenticate(&server, |config| {
            Account::recover(config, &email, &recovery_key, &password).map(|account| (account, ()))
        })
    }

    /// Revokes the current session and removes its local credentials. Call off the UI thread.
    pub fn sign_out(&self) -> Result<(), SyncError> {
        self.operate(|device| device.sync.account().logout())
    }

    /// Gets the authorized foreground event request. Refresh can rotate credentials, so this
    /// method can block. The app keeps its header only for the duration of the network call.
    pub fn event_request(&self, refresh: bool) -> Result<MobileAccountEventRequest, SyncError> {
        self.operate(|device| {
            let request = device.sync.account().events_request(refresh)?;
            let authorization = request
                .headers
                .into_iter()
                .find_map(|(name, value)| (name == "Authorization").then_some(value))
                .ok_or(Error::SignedOut)?;
            Ok(MobileAccountEventRequest {
                url: request.url,
                authorization,
                timeout_seconds: request.timeout.as_secs().try_into().unwrap_or(u32::MAX),
            })
        })
    }

    /// Updates devices and polls received tabs. If `share_tabs` is true, the supplied regular
    /// tabs replace this device's whole snapshot. False leaves that snapshot untouched.
    /// Call off the UI thread.
    pub fn refresh(
        &self,
        tabs: Vec<MobileOpenTab>,
        share_tabs: bool,
    ) -> Result<Vec<MobileInboxTab>, SyncError> {
        self.operate(|device| {
            let devices = device.sync.account().devices()?;
            lock(&self.projection).devices = devices
                .iter()
                .filter(|item| !item.current && item.verified)
                .map(|item| MobileDevice {
                    id: item.id.clone(),
                    name: item.name.clone(),
                    kind: match item.platform.as_str() {
                        "ios" | "android" => "phone",
                        "macos" | "windows" | "linux" => "desktop",
                        _ => "",
                    }
                    .into(),
                })
                .collect();

            let own_id = device.sync.account().device_id()?;
            if share_tabs {
                let tabs: Vec<_> = tabs
                    .into_iter()
                    .filter(|tab| valid_page(&tab.address))
                    .take(account::schema::MAX_SHARED_TABS)
                    .map(|tab| RemoteTab {
                        title: safe_title(&tab.title),
                        url: tab.address,
                        pinned: false,
                        last_used: None,
                        group: None,
                    })
                    .collect();
                if device.published.as_ref() != Some(&tabs) {
                    let record =
                        TabsRecord::of(&self.device_name, &self.platform, tabs.clone(), now_ms())
                            .to_record(&own_id, now_ms())?;
                    device.sync.store_mut().put(Collection::Tabs, record);
                    device.published = Some(tabs);
                }
            }

            let inbox = device.sync.account().poll_inbox()?;
            for tab in inbox.tabs {
                if valid_page(&tab.url) && !device.inbox.iter().any(|seen| seen.id == tab.id) {
                    device.inbox.push(tab);
                }
            }
            let age_limit = now_ms().saturating_sub(7 * 24 * 60 * 60 * 1000);
            device.inbox.retain(|tab| tab.sent_at >= age_limit);
            device
                .inbox
                .sort_by_key(|tab| std::cmp::Reverse(tab.sent_at));
            device.inbox.truncate(200);

            // Reading other devices is independent from deciding to upload the local snapshot.
            // A worker call with false must never send a queued local snapshot.
            if share_tabs {
                device.sync.sync_collection(Collection::Tabs)?;
                self.publish_remote_tabs(device, &own_id);
            } else {
                // A separate pull-only store ensures an unpublished local edit is never sent.
                let mut pull =
                    SyncEngine::new(device.sync.account().clone(), MemoryStore::new(&own_id));
                pull.sync_collection(Collection::Tabs)?;
                self.publish_remote_from(&pull, &own_id);
            }

            Ok(device
                .inbox
                .iter()
                .map(|tab| MobileInboxTab {
                    id: tab.id.clone(),
                    title: safe_title(&tab.title),
                    address: tab.url.clone(),
                    sent_at: tab.sent_at / 1000,
                })
                .collect())
        })
    }

    /// Removes the published snapshot when the person opts out. Call off the UI thread.
    pub fn clear_shared_tabs(&self) -> Result<(), SyncError> {
        self.operate(|device| {
            let own_id = device.sync.account().device_id()?;
            device
                .sync
                .store_mut()
                .delete(Collection::Tabs, &own_id, now_ms());
            device.published = None;
            device.sync.sync_collection(Collection::Tabs)?;
            Ok(())
        })
    }

    /// Acknowledges a received tab after the person opens or dismisses it. Call off the UI thread.
    pub fn acknowledge(&self, id: String) -> Result<(), SyncError> {
        self.operate(|device| {
            if let Some(index) = device.inbox.iter().position(|tab| tab.id == id) {
                device.sync.account().ack_tab(&device.inbox[index])?;
                device.inbox.remove(index);
            }
            Ok(())
        })
    }
}

impl MobileAccount {
    fn ensure_enabled(&self) -> Result<(), SyncError> {
        if sync_enabled() {
            Ok(())
        } else {
            Err(SyncError::Unavailable)
        }
    }

    fn authenticate<T>(
        &self,
        server: &str,
        start: impl FnOnce(AccountConfig) -> account::Result<(Account, T)>,
    ) -> Result<T, SyncError> {
        self.ensure_enabled()?;
        let mut guard = lock(&self.session);
        if guard.is_some() {
            return Err(SyncError::Failed {
                reason: "already signed in".into(),
            });
        }
        let (account, answer) = start(self.config(server)?).map_err(error)?;
        self.install(&mut guard, account)?;
        Ok(answer)
    }

    fn install(&self, guard: &mut Option<Device>, account: Account) -> Result<(), SyncError> {
        let state = account.session_state().ok_or(SyncError::NotSignedIn)?;
        *lock(&self.projection) = Projection {
            account: MobileAccountView {
                email: Some(state.email.clone()),
                server: Some(state.server.clone()),
            },
            ..Projection::default()
        };
        *guard = Some(Device {
            sync: SyncEngine::new(account, MemoryStore::new(&state.device_id))
                .with_collections(&[Collection::Tabs]),
            published: None,
            inbox: Vec::new(),
        });
        Ok(())
    }

    fn config(&self, value: &str) -> Result<AccountConfig, SyncError> {
        let server = server_address(value).ok_or_else(|| SyncError::Failed {
            reason: "invalid server address".into(),
        })?;
        let mut config = AccountConfig::new(server, &self.device_name, &self.platform);
        config.transport = Some(Arc::new(PlatformTransport(self.transport.clone())));
        let secrets = self.secrets.clone();
        let credential_failed = self.credential_failed.clone();
        config.on_state = Some(Arc::new(move |session| {
            let result = match session {
                Some(session) => serde_json::to_vec(session)
                    .ok()
                    .map(|bytes| secrets.save(bytes)),
                None => Some(secrets.save(Vec::new())),
            };
            credential_failed.store(!matches!(result, Some(Ok(()))), Ordering::Release);
        }));
        Ok(config)
    }

    fn operate<T>(
        &self,
        fun: impl FnOnce(&mut Device) -> account::Result<T>,
    ) -> Result<T, SyncError> {
        self.ensure_enabled()?;
        let mut guard = lock(&self.session);
        let device = guard.as_mut().ok_or(SyncError::NotSignedIn)?;
        let result = fun(device);
        if !device.sync.account().is_signed_in() {
            *guard = None;
            *lock(&self.projection) = Projection::default();
        }
        if self.credential_failed.load(Ordering::Acquire) {
            return Err(SyncError::Unavailable);
        }
        result.map_err(error)
    }

    fn publish_remote_tabs(&self, device: &Device, own_id: &str) {
        self.publish_remote_from(&device.sync, own_id);
    }

    fn publish_remote_from(&self, engine: &SyncEngine<MemoryStore>, own_id: &str) {
        let mut tabs = Vec::new();
        for wire in engine.store().live(Collection::Tabs) {
            if wire.id == own_id {
                continue;
            }
            let Ok(record) = TabsRecord::from_record(wire) else {
                continue;
            };
            tabs.extend(
                record
                    .tabs
                    .into_iter()
                    .filter(|tab| valid_page(&tab.url))
                    .take(account::schema::MAX_SHARED_TABS)
                    .map(|tab| MobileRemoteTab {
                        device_id: wire.id.clone(),
                        device_name: safe_title(&record.device_name),
                        title: safe_title(&tab.title),
                        address: tab.url,
                        last_used: Some(tab.last_used.unwrap_or(wire.updated_at) / 1000),
                    }),
            );
        }
        tabs.sort_by_key(|tab| std::cmp::Reverse(tab.last_used));
        lock(&self.projection).tabs = tabs;
    }
}

impl SyncProvider for MobileAccount {
    fn signed_in(&self) -> bool {
        lock(&self.projection).account.email.is_some()
    }

    fn devices(&self) -> Vec<MobileDevice> {
        lock(&self.projection).devices.clone()
    }

    fn remote_tabs(&self) -> Vec<MobileRemoteTab> {
        lock(&self.projection).tabs.clone()
    }

    fn send_tab(&self, device_id: String, title: String, address: String) -> Result<(), SyncError> {
        if !valid_page(&address) {
            return Err(SyncError::Failed {
                reason: "only web pages can be sent".into(),
            });
        }
        self.operate(|device| {
            device
                .sync
                .account()
                .send_tab(&device_id, &address, &safe_title(&title))
        })
    }
}

struct PlatformTransport(Arc<dyn MobileAccountTransport>);

impl Transport for PlatformTransport {
    fn execute(&self, request: HttpRequest) -> account::Result<HttpResponse> {
        let response = self
            .0
            .request(MobileAccountRequest {
                method: request.method.as_str().into(),
                url: request.url,
                headers: request.headers.into_iter().collect(),
                body: request.body.unwrap_or_default(),
                timeout_seconds: request.timeout.as_secs().try_into().unwrap_or(u32::MAX),
            })
            .map_err(|_| Error::Network("mobile account request did not complete".into()))?;
        if response.body.len() as u64 > account::transport::MAX_RESPONSE {
            return Err(Error::Network(
                "mobile account response was too large".into(),
            ));
        }
        Ok(HttpResponse {
            status: response.status,
            headers: response.headers.into_iter().collect(),
            body: response.body,
        })
    }

    fn stream(&self, _: HttpRequest) -> account::Result<HttpStream> {
        Err(Error::Network(
            "mobile calls use foreground and background polling".into(),
        ))
    }
}

fn error(error: Error) -> SyncError {
    match error.kind() {
        ErrorKind::SignedOut => SyncError::NotSignedIn,
        ErrorKind::Offline => SyncError::Unavailable,
        kind => SyncError::Failed {
            reason: format!("{kind:?}"),
        },
    }
}

fn server_address(value: &str) -> Option<String> {
    let value = value.trim();
    if value.len() > 400 || value.contains('\\') {
        return None;
    }
    let url = Url::parse(value).ok()?;
    if !valid_page(url.as_str()) || url.query().is_some() || url.fragment().is_some() {
        return None;
    }
    let loopback = match url.host()? {
        Host::Domain(host) => host == "localhost" || host.ends_with(".localhost"),
        Host::Ipv4(host) => host == std::net::Ipv4Addr::LOCALHOST,
        Host::Ipv6(host) => host.is_loopback(),
    };
    (url.scheme() == "https" || loopback).then(|| url.as_str().trim_end_matches('/').to_owned())
}

fn valid_page(address: &str) -> bool {
    address.len() <= 4096
        && Url::parse(address).is_ok_and(|url| {
            matches!(url.scheme(), "https" | "http")
                && url.has_host()
                && url.username().is_empty()
                && url.password().is_none()
        })
}

fn safe_title(title: &str) -> String {
    title
        .chars()
        .filter(|c| !c.is_control())
        .take(512)
        .collect()
}

fn now_ms() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |time| time.as_millis() as u64)
}

fn lock<T>(value: &Mutex<T>) -> MutexGuard<'_, T> {
    value.lock().unwrap_or_else(|error| error.into_inner())
}
