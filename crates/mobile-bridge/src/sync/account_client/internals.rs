//! What the exported methods share: the session, the config and the remote tabs.

use super::*;

impl MobileAccount {
    pub(super) fn ensure_enabled(&self) -> Result<(), SyncError> {
        if sync_enabled() {
            Ok(())
        } else {
            Err(SyncError::Unavailable)
        }
    }

    pub(super) fn authenticate<T>(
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

    pub(super) fn install(
        &self,
        guard: &mut Option<Device>,
        account: Account,
    ) -> Result<(), SyncError> {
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

    pub(super) fn config(&self, value: &str) -> Result<AccountConfig, SyncError> {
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

    pub(super) fn operate<T>(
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

    pub(super) fn publish_remote_tabs(&self, device: &Device, own_id: &str) {
        self.publish_remote_from(&device.sync, own_id);
    }

    pub(super) fn publish_remote_from(&self, engine: &SyncEngine<MemoryStore>, own_id: &str) {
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
