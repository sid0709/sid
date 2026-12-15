//! The methods the apps call: sign in, refresh, send tabs.

use super::*;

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
            google: Mutex::default(),
            apple: Mutex::default(),
            flow: Mutex::default(),
            approvals: Mutex::default(),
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

    /// Creates an account on a server that may ask for an invite code (a closed beta). A blank
    /// code is the same as none. Returns a recovery key to show once. Call off the UI thread.
    pub fn register_with_invite(
        &self,
        server: String,
        email: String,
        password: String,
        invite: String,
    ) -> Result<String, SyncError> {
        let password = Zeroizing::new(password);
        let invite = invite_code(&invite);
        self.authenticate(&server, |mut config| {
            config.invite = invite;
            Account::register(config, &email, &password)
                .map(|result| (result.account, result.recovery_key))
        })
    }

    /// Hands the server this device's push token (`provider` is `apns` on iPhone and iPad), so
    /// that a tab sent here can wake the app. Call off the UI thread.
    pub fn set_push_token(&self, provider: String, token: String) -> Result<(), SyncError> {
        let token = push_token(&token).ok_or_else(|| SyncError::Failed {
            reason: "invalid push token".into(),
        })?;
        self.operate(|device| device.sync.account().set_push_token(&provider, &token))
    }

    /// Takes this device's push token back from the server, so that a sent tab no longer wakes the
    /// app. Call off the UI thread.
    pub fn clear_push_token(&self) -> Result<(), SyncError> {
        self.operate(|device| device.sync.account().clear_push_token())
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

    /// Deletes the account and everything the server holds for it, once the password is right.
    /// This device is signed out; what is on it stays. Call off the UI thread.
    pub fn delete_account(&self, password: String) -> Result<(), SyncError> {
        let password = Zeroizing::new(password);
        self.operate(|device| device.sync.account().delete_account(&password))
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
