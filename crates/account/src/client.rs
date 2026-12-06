//! [`Account`]: signing up and in, the device list, passwords and recovery. Send-tab, the event stream and sync are
//! further `impl Account` blocks in `sendtab`, `events` and `sync`.
//!
//! Every call blocks. Key derivation (Argon2id, 64 MiB) takes a second or more on a phone: call `register`, `login`,
//! `recover` and the password calls from a background thread.

use std::{
    collections::VecDeque,
    sync::{Arc, Mutex, MutexGuard},
    time::{Duration, SystemTime, UNIX_EPOCH},
};

use serde::{Serialize, de::DeserializeOwned};
use serde_json::Value;

use crate::{
    api::Api,
    crypto::{
        AccountKey, DeviceKeys, KdfParams, PasswordKeys, RecoveryKey, b64_decode, b64_decode_fixed,
        b64_encode, device_key_proof, key_proof_matches, normalize_email,
    },
    error::{Error, Result},
    protocol::{
        AccountInfo, ChangePasswordRequest, DeviceList, DevicePatch, DeviceRegistration,
        LoginRequest, LoginResponse, PreloginRequest, PreloginResponse, ReauthRequest,
        RecoveryBeginRequest, RecoveryBeginResponse, RecoveryBlock, RecoveryCompleteRequest,
        RefreshRequest, RefreshResponse, RegisterRequest, RegisterResponse, RotateRecoveryRequest,
        ServerInfo, SessionTokens,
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

impl Account {
    // ---- entry points ------------------------------------------------------------------------------------

    /// Makes an account and signs this device in. The recovery key in the answer is shown once.
    pub fn register(config: AccountConfig, email: &str, password: &str) -> Result<Registration> {
        check_new_password(password)?;
        let api = Api::new(&config.server, config.transport()?)?;
        let email = normalize_email(email);
        let info = server_info(&api)?;

        let keys = PasswordKeys::derive(password, &email, &info.kdf)?;
        let account_key = AccountKey::generate();
        let recovery = RecoveryKey::generate();
        let device = DeviceKeys::generate();
        let device_id = random_id();
        let proof = device_key_proof(&account_key, &device_id, &device.public_key());

        let request = RegisterRequest {
            email: &email,
            auth_key: keys.auth_key_b64(),
            kdf: &info.kdf,
            wrapped_ak: b64_encode(keys.wrap(&account_key, &email)?),
            recovery: RecoveryBlock {
                auth: recovery.auth_b64(),
                wrapped_ak: b64_encode(recovery.wrap(&account_key, &email)?),
            },
            device: registration(&device_id, &config.device, &device, Some(proof)),
            invite: config.invite.as_deref(),
        };
        let answer: RegisterResponse =
            api.call(Method::Post, "/v1/accounts", None, Some(&request))?;
        let account = Self::from_parts(
            &config,
            api,
            &email,
            &answer.account_id,
            &answer.device_id,
            &info.kdf,
            account_key,
            device,
            &answer.session,
        );
        Ok(Registration {
            account,
            recovery_key: recovery.display(),
        })
    }

    /// Signs this device in with the email and password.
    pub fn login(config: AccountConfig, email: &str, password: &str) -> Result<Self> {
        let api = Api::new(&config.server, config.transport()?)?;
        let email = normalize_email(email);
        let prelogin: PreloginResponse = api.call(
            Method::Post,
            "/v1/accounts/prelogin",
            None,
            Some(&PreloginRequest { email: &email }),
        )?;
        prelogin.kdf.validate()?;
        let keys = PasswordKeys::derive(password, &email, &prelogin.kdf)?;
        let device = DeviceKeys::generate();
        let device_id = random_id();
        let request = LoginRequest {
            email: &email,
            auth_key: keys.auth_key_b64(),
            device: registration(&device_id, &config.device, &device, None),
        };
        let answer: LoginResponse = api.call(Method::Post, "/v1/sessions", None, Some(&request))?;
        if answer.kdf != prelogin.kdf {
            return Err(Error::Protocol(
                "the account's key derivation changed during sign-in; try again".into(),
            ));
        }
        let wrapped = b64_decode(&answer.wrapped_ak)?;
        let account_key = keys.unwrap(&wrapped, &email).map_err(|_| {
            Error::Protocol("the account key does not open with this password".into())
        })?;
        let account = Self::from_parts(
            &config,
            api,
            &email,
            &answer.account_id,
            &answer.device_id,
            &answer.kdf,
            account_key,
            device,
            &answer.session,
        );
        // The proof needs the account key, which only a sign-in's answer gave this device.
        let proof = device_key_proof(
            &account.shared.key,
            &answer.device_id,
            &account.shared.device.public_key(),
        );
        account.authed_empty(
            Method::Patch,
            &format!("/v1/devices/{}", answer.device_id),
            Some(&DevicePatch {
                name: None,
                key_proof: Some(&b64_encode(proof)),
            }),
        )?;
        Ok(account)
    }

    /// Sets a new password with the recovery key and signs this device in. Every other device is signed out.
    pub fn recover(
        config: AccountConfig,
        email: &str,
        recovery_key: &str,
        new_password: &str,
    ) -> Result<Self> {
        check_new_password(new_password)?;
        // A typing mistake is found here, before anything is sent.
        let recovery = RecoveryKey::parse(recovery_key)?;
        let api = Api::new(&config.server, config.transport()?)?;
        let email = normalize_email(email);
        let begun: RecoveryBeginResponse = api.call(
            Method::Post,
            "/v1/recovery/begin",
            None,
            Some(&RecoveryBeginRequest {
                email: &email,
                recovery_auth: recovery.auth_b64(),
            }),
        )?;
        let account_key = recovery
            .unwrap(&b64_decode(&begun.wrapped_ak)?, &email)
            .map_err(|_| Error::Protocol("the recovery wrap does not open with this key".into()))?;
        let info = server_info(&api)?;
        let keys = PasswordKeys::derive(new_password, &email, &info.kdf)?;
        let device = DeviceKeys::generate();
        let device_id = random_id();
        let proof = device_key_proof(&account_key, &device_id, &device.public_key());
        let request = RecoveryCompleteRequest {
            recovery_session: &begun.recovery_session,
            new_auth_key: keys.auth_key_b64(),
            kdf: &info.kdf,
            wrapped_ak: b64_encode(keys.wrap(&account_key, &email)?),
            device: registration(&device_id, &config.device, &device, Some(proof)),
        };
        let answer: LoginResponse =
            api.call(Method::Post, "/v1/recovery/complete", None, Some(&request))?;
        Ok(Self::from_parts(
            &config,
            api,
            &email,
            &answer.account_id,
            &answer.device_id,
            &info.kdf,
            account_key,
            device,
            &answer.session,
        ))
    }

    /// Picks a stored session up again (after a restart).
    pub fn resume(config: AccountConfig, state: SessionState) -> Result<Self> {
        let api = Api::new(&state.server, config.transport()?)?;
        let key = AccountKey::from_bytes(b64_decode_fixed::<32>(&state.account_key)?);
        let device = DeviceKeys::from_secret_bytes(b64_decode_fixed::<32>(&state.device_secret)?);
        Ok(Self {
            shared: Arc::new(Shared {
                api,
                key,
                device,
                state: Mutex::new(Some(state)),
                refresh_lock: Mutex::new(()),
                listener: config.on_state.clone(),
                clock: config.clock(),
                seen_tabs: Mutex::new(VecDeque::new()),
            }),
        })
    }

    #[allow(clippy::too_many_arguments)]
    fn from_parts(
        config: &AccountConfig,
        api: Api,
        email: &str,
        account_id: &str,
        device_id: &str,
        kdf: &KdfParams,
        key: AccountKey,
        device: DeviceKeys,
        session: &SessionTokens,
    ) -> Self {
        let state = SessionState {
            server: api.base().to_owned(),
            email: email.to_owned(),
            account_id: account_id.to_owned(),
            device_id: device_id.to_owned(),
            device_name: config.device.name.clone(),
            platform: config.device.platform.clone(),
            kdf: kdf.clone(),
            account_key: b64_encode(*key.to_bytes()),
            device_secret: b64_encode(*device.secret_bytes()),
            access_token: session.access_token.clone(),
            access_expires_at: session.access_expires_at,
            refresh_token: session.refresh_token.clone(),
            refresh_expires_at: session.refresh_expires_at,
        };
        let account = Self {
            shared: Arc::new(Shared {
                api,
                key,
                device,
                state: Mutex::new(Some(state)),
                refresh_lock: Mutex::new(()),
                listener: config.on_state.clone(),
                clock: config.clock(),
                seen_tabs: Mutex::new(VecDeque::new()),
            }),
        };
        account.notify();
        account
    }

    // ---- state -------------------------------------------------------------------------------------------

    /// The state to store, or `None` once signed out.
    pub fn session_state(&self) -> Option<SessionState> {
        lock(&self.shared.state).clone()
    }

    pub fn is_signed_in(&self) -> bool {
        lock(&self.shared.state).is_some()
    }

    pub fn email(&self) -> Option<String> {
        lock(&self.shared.state)
            .as_ref()
            .map(|state| state.email.clone())
    }

    pub fn account_id(&self) -> Result<String> {
        self.with_state(|state| state.account_id.clone())
    }

    pub fn device_id(&self) -> Result<String> {
        self.with_state(|state| state.device_id.clone())
    }

    /// Makes record ids for the store: keyed for items with a natural key, random otherwise.
    pub fn record_ids(&self) -> RecordIds {
        RecordIds::new(self.shared.key.clone())
    }

    pub(crate) fn key(&self) -> &AccountKey {
        &self.shared.key
    }

    pub(crate) fn device_keys(&self) -> &DeviceKeys {
        &self.shared.device
    }

    pub(crate) fn now(&self) -> u64 {
        (self.shared.clock)()
    }

    pub(crate) fn with_state<T>(&self, read: impl FnOnce(&SessionState) -> T) -> Result<T> {
        lock(&self.shared.state)
            .as_ref()
            .map(read)
            .ok_or(Error::SignedOut)
    }

    fn notify(&self) {
        if let Some(listener) = &self.shared.listener {
            let snapshot = lock(&self.shared.state).clone();
            listener(snapshot.as_ref());
        }
    }

    fn end_session(&self) {
        *lock(&self.shared.state) = None;
        self.notify();
    }

    // ---- authenticated calls -----------------------------------------------------------------------------

    /// A usable access token, refreshing first when it is about to expire (or `force`).
    pub(crate) fn access_token(&self, force: bool) -> Result<String> {
        let _only_one_refresh = lock(&self.shared.refresh_lock);
        let (token, expires_at, refresh) = self.with_state(|state| {
            (
                state.access_token.clone(),
                state.access_expires_at,
                state.refresh_token.clone(),
            )
        })?;
        if !force && self.now() + 30 < expires_at {
            return Ok(token);
        }
        let mut last = None;
        for attempt in 0..3u64 {
            let request = RefreshRequest {
                refresh_token: &refresh,
                scopes: None,
            };
            match self.shared.api.call::<RefreshResponse>(
                Method::Post,
                "/v1/sessions/refresh",
                None,
                Some(&request),
            ) {
                Ok(answer) => {
                    let session = answer.session;
                    let token = session.access_token.clone();
                    if let Some(state) = lock(&self.shared.state).as_mut() {
                        state.access_token = session.access_token;
                        state.access_expires_at = session.access_expires_at;
                        state.refresh_token = session.refresh_token;
                        state.refresh_expires_at = session.refresh_expires_at;
                    }
                    self.notify();
                    return Ok(token);
                }
                Err(Error::Api { ref code, .. }) if code == "invalid_refresh" => {
                    self.end_session();
                    return Err(Error::SignedOut);
                }
                // The answer may have been lost; the server lets the same token try again for a few seconds.
                Err(error) if error.is_transient() && attempt < 2 => {
                    std::thread::sleep(Duration::from_millis(500 * (attempt + 1)));
                    last = Some(error);
                }
                Err(error) => return Err(error),
            }
        }
        Err(last.unwrap_or(Error::Network("refresh failed".into())))
    }

    fn authed_raw(
        &self,
        method: Method,
        path: &str,
        body: Option<&impl Serialize>,
    ) -> Result<HttpResponse> {
        let mut forced = false;
        loop {
            let token = self.access_token(forced)?;
            match self.shared.api.send(method, path, Some(&token), body) {
                Err(Error::Api {
                    status: 401,
                    ref code,
                    ..
                }) if code == "unauthorized" => {
                    if forced {
                        // A fresh token was refused as well: the device is gone.
                        self.end_session();
                        return Err(Error::SignedOut);
                    }
                    forced = true;
                }
                other => return other,
            }
        }
    }

    pub(crate) fn authed<T: DeserializeOwned>(
        &self,
        method: Method,
        path: &str,
        body: Option<&impl Serialize>,
    ) -> Result<T> {
        let response = self.authed_raw(method, path, body)?;
        serde_json::from_slice(&response.body)
            .map_err(|_| Error::Protocol("the answer is not what the protocol says".into()))
    }

    pub(crate) fn authed_empty(
        &self,
        method: Method,
        path: &str,
        body: Option<&impl Serialize>,
    ) -> Result<()> {
        self.authed_raw(method, path, body).map(|_| ())
    }

    pub(crate) fn api(&self) -> &Api {
        &self.shared.api
    }

    // ---- the account -------------------------------------------------------------------------------------

    /// What the server says about the account.
    pub fn info(&self) -> Result<AccountInfo> {
        self.authed(Method::Get, "/v1/account", None::<&()>)
    }

    /// What the server says about itself (no sign-in needed).
    pub fn server_info(&self) -> Result<ServerInfo> {
        self.shared
            .api
            .call(Method::Get, "/v1/info", None, None::<&()>)
    }

    /// Signs this device out: the server forgets the session and the device, and so does this account object.
    /// Local data stays; the host decides what to do with it.
    pub fn logout(&self) -> Result<()> {
        let outcome = self.authed_empty(Method::Delete, "/v1/sessions", None::<&()>);
        match outcome {
            Ok(()) | Err(Error::SignedOut) => {
                self.end_session();
                Ok(())
            }
            Err(error) => Err(error),
        }
    }

    /// Signs every other device out.
    pub fn sign_out_other_devices(&self) -> Result<usize> {
        let answer: Value = self.authed(Method::Post, "/v1/sessions/revoke-others", None::<&()>)?;
        Ok(answer["removed"].as_u64().unwrap_or(0) as usize)
    }

    /// Signs every device out, this one last.
    pub fn sign_out_everywhere(&self) -> Result<()> {
        self.sign_out_other_devices()?;
        self.logout()
    }

    /// The master key of `password` for this account, to answer a re-authentication.
    fn auth_key_of(&self, password: &str) -> Result<String> {
        let (email, kdf) = self.with_state(|state| (state.email.clone(), state.kdf.clone()))?;
        kdf.validate()?;
        Ok(PasswordKeys::derive(password, &email, &kdf)?.auth_key_b64())
    }

    /// Changes the password. The data is not re-encrypted: only the wrap of the account key changes. Every other
    /// device is signed out.
    pub fn change_password(&self, old_password: &str, new_password: &str) -> Result<()> {
        check_new_password(new_password)?;
        let auth_key = self.auth_key_of(old_password)?;
        let email = self.with_state(|state| state.email.clone())?;
        let info = server_info(&self.shared.api)?;
        let keys = PasswordKeys::derive(new_password, &email, &info.kdf)?;
        let request = ChangePasswordRequest {
            auth_key,
            new_auth_key: keys.auth_key_b64(),
            kdf: &info.kdf,
            wrapped_ak: b64_encode(keys.wrap(&self.shared.key, &email)?),
        };
        self.authed_empty(Method::Post, "/v1/account/password", Some(&request))?;
        if let Some(state) = lock(&self.shared.state).as_mut() {
            state.kdf = info.kdf;
        }
        self.notify();
        Ok(())
    }

    /// Makes a new recovery key (the old one stops working) and returns it for the person to write down.
    pub fn rotate_recovery_key(&self, password: &str) -> Result<String> {
        let auth_key = self.auth_key_of(password)?;
        let email = self.with_state(|state| state.email.clone())?;
        let recovery = RecoveryKey::generate();
        let request = RotateRecoveryRequest {
            auth_key,
            recovery: RecoveryBlock {
                auth: recovery.auth_b64(),
                wrapped_ak: b64_encode(recovery.wrap(&self.shared.key, &email)?),
            },
        };
        self.authed_empty(Method::Post, "/v1/account/recovery-key", Some(&request))?;
        Ok(recovery.display())
    }

    /// Deletes the account and everything the server holds for it. Local data stays.
    pub fn delete_account(&self, password: &str) -> Result<()> {
        let request = ReauthRequest {
            auth_key: self.auth_key_of(password)?,
        };
        self.authed_empty(Method::Post, "/v1/account/delete", Some(&request))?;
        self.end_session();
        Ok(())
    }

    /// Everything the server holds, as the JSON document of protocol 4.6 (ciphertext and wrapped keys).
    pub fn export_server_data(&self, password: &str) -> Result<Value> {
        let request = ReauthRequest {
            auth_key: self.auth_key_of(password)?,
        };
        self.authed(Method::Post, "/v1/account/export", Some(&request))
    }

    /// Erases everything synced from the server ("reset sync"). Other devices notice at their next sync and upload
    /// their own copies again; nothing is deleted on this device or on theirs.
    pub fn reset_sync_data(&self) -> Result<()> {
        self.authed_empty(Method::Delete, "/v1/sync", None::<&()>)
    }

    /// Asks the server to send the verification mail again.
    pub fn resend_verification(&self) -> Result<()> {
        self.authed_empty(Method::Post, "/v1/account/verification", None::<&()>)
    }

    // ---- devices -----------------------------------------------------------------------------------------

    /// The account's devices.
    pub fn devices(&self) -> Result<Vec<DeviceEntry>> {
        let list: DeviceList = self.authed(Method::Get, "/v1/devices", None::<&()>)?;
        list.devices
            .into_iter()
            .map(|device| {
                let public_key = b64_decode_fixed::<32>(&device.public_key)?;
                let verified = device
                    .key_proof
                    .as_deref()
                    .and_then(|proof| b64_decode(proof).ok())
                    .is_some_and(|proof| {
                        key_proof_matches(&self.shared.key, &device.id, &public_key, &proof)
                    });
                Ok(DeviceEntry {
                    id: device.id,
                    name: device.name,
                    platform: device.platform,
                    public_key,
                    created_at: device.created_at,
                    last_seen_at: device.last_seen_at,
                    current: device.current,
                    verified,
                })
            })
            .collect()
    }

    pub fn rename_device(&self, device_id: &str, name: &str) -> Result<()> {
        self.authed_empty(
            Method::Patch,
            &format!("/v1/devices/{device_id}"),
            Some(&DevicePatch {
                name: Some(name),
                key_proof: None,
            }),
        )
    }

    /// Removes a device: it is signed out at once and its open tabs disappear from the other devices.
    pub fn remove_device(&self, device_id: &str) -> Result<()> {
        self.authed_empty(
            Method::Delete,
            &format!("/v1/devices/{device_id}"),
            None::<&()>,
        )
    }

    /// Hands the server this device's push token (APNs or FCM), so that send-tab can wake it.
    pub fn set_push_token(&self, provider: &str, token: &str) -> Result<()> {
        let device_id = self.device_id()?;
        self.authed_empty(
            Method::Put,
            &format!("/v1/devices/{device_id}/push"),
            Some(&serde_json::json!({ "provider": provider, "token": token })),
        )
    }

    /// A token for another service of the same account (aliases, relay), with only the scopes that service needs.
    pub fn scoped_access_token(&self, scopes: &[&str]) -> Result<SessionTokensView> {
        // Asking with the refresh token rotates it, so it goes through the normal path and the new pair is kept.
        let _only_one_refresh = lock(&self.shared.refresh_lock);
        let refresh = self.with_state(|state| state.refresh_token.clone())?;
        let scopes: Vec<String> = scopes.iter().map(|scope| (*scope).to_owned()).collect();
        let request = RefreshRequest {
            refresh_token: &refresh,
            scopes: Some(&scopes),
        };
        let answer: RefreshResponse = self
            .shared
            .api
            .call(Method::Post, "/v1/sessions/refresh", None, Some(&request))
            .inspect_err(|error| {
                if matches!(error, Error::Api { code, .. } if code == "invalid_refresh") {
                    self.end_session();
                }
            })?;
        // The refresh token rotated: keep the new one (the narrow access token is handed out, not stored).
        if let Some(state) = lock(&self.shared.state).as_mut() {
            state.refresh_token = answer.session.refresh_token.clone();
            state.refresh_expires_at = answer.session.refresh_expires_at;
        }
        self.notify();
        Ok(SessionTokensView {
            access_token: answer.session.access_token,
            expires_at: answer.session.access_expires_at,
        })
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

#[cfg(test)]
mod tests {
    use super::*;

    fn is_send_sync<T: Send + Sync>() {}
    fn is_send<T: Send>() {}

    #[test]
    fn the_handles_can_cross_threads() {
        is_send_sync::<Account>();
        is_send_sync::<AccountConfig>();
        is_send_sync::<SessionState>();
        is_send::<crate::sync::SyncEngine<crate::sync::MemoryStore>>();
        is_send::<crate::events::EventStream>();
    }

    #[test]
    fn a_short_password_is_refused_before_anything_is_sent() {
        // The server address would be refused too; the password check comes first and needs no network.
        let config = AccountConfig::new("https://sid.invalid", "Mac", "macos");
        assert!(matches!(
            Account::register(config.clone(), "kim@example.com", "short"),
            Err(Error::Invalid(_))
        ));
        assert!(matches!(
            Account::recover(
                config,
                "kim@example.com",
                "not a key",
                "long enough password"
            ),
            Err(Error::RecoveryKeyTypo)
        ));
    }
}
