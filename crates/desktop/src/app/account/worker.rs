//! The thread of an account: it keeps the session, the devices, the inbox and the sync going.

use super::*;

pub(super) struct Worker {
    pub(super) folder: Option<PathBuf>,
    pub(super) credentials: Arc<dyn credentials::Credentials>,
    pub(super) device_name: String,
    /// Lets the threads that wait (on a join request, for a code) hand their result back to this worker.
    pub(super) sender: SyncSender<Message>,
    pub(super) state: Arc<Mutex<State>>,
    pub(super) transport: Option<Arc<dyn Transport>>,
    pub(super) credential_failure: Arc<AtomicBool>,
}

impl Worker {
    pub(super) fn run(self, receiver: Receiver<Message>) {
        let result = self.resume();
        self.finish(result);
        let mut backoff = account::backoff::Backoff::new();
        let mut watch: Option<send_tabs::Watch> = None;
        let mut next_devices = Instant::now() + DEVICES_INTERVAL;
        let mut next_inbox = Instant::now();
        loop {
            let mut wait = DEVICES_INTERVAL;
            if let Ok(account) = self.account()
                && self.folder.is_some()
            {
                wait = Duration::from_secs(2);
                if watch
                    .as_ref()
                    .is_none_or(|watch| !watch.is_current(&account))
                {
                    watch = send_tabs::Watch::start(account, &self.state);
                    next_inbox = Instant::now();
                }
                let inbox_event = std::mem::take(&mut lock(&self.state).inbox_due);
                if inbox_event || Instant::now() >= next_inbox {
                    self.receive_tabs();
                    next_inbox = Instant::now() + Duration::from_secs(60);
                }
                if Instant::now() >= next_devices {
                    let result = self.refresh_devices().and_then(|()| self.refresh_joins());
                    self.finish(result);
                    next_devices = Instant::now() + DEVICES_INTERVAL;
                }
                if std::mem::take(&mut lock(&self.state).deletion_due) {
                    let result = self.refresh_devices();
                    self.finish(result);
                }
                if std::mem::take(&mut lock(&self.state).approvals.due) {
                    // A request may be gone when another device answered it; that is no error to show.
                    let _ = self.refresh_joins();
                }
            } else {
                watch = None;
                if lock(&self.state)
                    .account
                    .as_ref()
                    .is_some_and(|account| !account.is_signed_in())
                {
                    self.finish(Err(Error::SignedOut));
                }
            }
            match receiver.recv_timeout(wait) {
                Ok(Message::Request(command)) => {
                    self.set_loading();
                    let result = self.perform(command);
                    self.finish(result);
                }
                Ok(Message::Sync(input, consent_revision, reply)) => {
                    if !self.sync_consent_is_current(consent_revision) {
                        continue;
                    }
                    let result = self.sync(*input, consent_revision, &mut |part| {
                        self.publish_part(&part);
                        let _ = reply.unbounded_send(SyncUpdate::Part(part));
                    });
                    self.publish_sync(&result, &mut backoff);
                    let _ = reply.unbounded_send(SyncUpdate::Done(result));
                }
                Ok(Message::Applied(applied)) => {
                    if let (Ok(account), Some(folder)) = (self.account(), self.folder.as_deref()) {
                        let _ = sync::remember(&account, folder, applied);
                    }
                }
                Ok(Message::Joined(account)) => {
                    let result = self.joined(*account, None);
                    self.finish(result);
                }
                Ok(Message::ApprovalCode(approval, code)) => self.approval_code(*approval, code),
                Ok(Message::ApprovalClosed(id)) => self.approval_closed(&id),
                Err(RecvTimeoutError::Timeout) => {}
                Err(RecvTimeoutError::Disconnected) => return,
            }
        }
    }

    pub(super) fn config(&self, server: &str) -> AccountConfig {
        let mut config = AccountConfig::new(server, self.device_name.clone(), std::env::consts::OS);
        let credentials = self.credentials.clone();
        let failure = self.credential_failure.clone();
        config.on_state = Some(Arc::new(move |state| {
            failure.store(credentials.keep(state).is_err(), Ordering::Release);
        }));
        config.transport.clone_from(&self.transport);
        config
    }

    fn resume(&self) -> Result<(), Error> {
        let Some(session) = self.credentials.load()? else {
            return Ok(());
        };
        server_address(&session.server).ok_or(Error::Invalid("account server address"))?;
        let config = self.config(&session.server);
        self.install(Account::resume(config, session)?, None);
        self.refresh_devices()?;
        // An older server has no join requests: that is no error to show.
        let _ = self.refresh_joins();
        Ok(())
    }

    pub(super) fn install(&self, account: Account, key: Option<Zeroizing<String>>) {
        let mailbox = self
            .folder
            .as_deref()
            .and_then(|folder| send_tabs::load(folder, &account).ok());
        let last_sync = self
            .folder
            .as_deref()
            .and_then(|folder| sync::last_success(folder, &account).ok().flatten());
        let mut state = lock(&self.state);
        state.view.last_sync = last_sync;
        state.mailbox = mailbox.unwrap_or_default();
        state.view.inbox = state.mailbox.tabs.clone();
        state.view.email = account.email();
        state.view.server = account
            .session_state()
            .map(|state| state.server.clone())
            .unwrap_or_default();
        state.view.devices.clear();
        state.view.pending_recovery = key.is_some();
        state.recovery = key;
        state.account = Some(Arc::new(account));
    }

    fn set_loading(&self) {
        let mut state = lock(&self.state);
        state.view.loading = true;
        state.view.error = None;
        state.view.revision = state.view.revision.wrapping_add(1);
    }

    pub(super) fn account(&self) -> Result<Arc<Account>, Error> {
        lock(&self.state)
            .account
            .clone()
            .filter(|account| account.is_signed_in())
            .ok_or(Error::SignedOut)
    }

    fn authenticate(&self, credentials: commands::Authentication) -> Result<(), Error> {
        if self.account().is_ok() {
            return Err(Error::Invalid("already signed in"));
        }
        let mut config = self.config(&credentials.server);
        if !credentials.device_name.is_empty() {
            config.device.name = credentials.device_name;
        }
        config.invite = credentials.invite;
        let (account, key) = match credentials.kind {
            commands::AuthenticationKind::Register => {
                let registration =
                    Account::register(config, &credentials.email, &credentials.password)?;
                (
                    registration.account,
                    Some(Zeroizing::new(registration.recovery_key)),
                )
            }
            commands::AuthenticationKind::SignIn => (
                Account::login(config, &credentials.email, &credentials.password)?,
                None,
            ),
            commands::AuthenticationKind::Recover(recovery_key) => (
                Account::recover(
                    config,
                    &credentials.email,
                    &recovery_key,
                    &credentials.password,
                )?,
                None,
            ),
        };
        self.install(account, key);
        self.refresh_devices()
    }

    fn perform(&self, command: Command) -> Result<(), Error> {
        match command {
            Command::Authenticate(credentials) => self.authenticate(credentials),
            Command::RefreshDevices => self.refresh_devices(),
            Command::AcknowledgeTab(id) => self.acknowledge_tab(&id),
            Command::SignOut => self.account()?.logout(),
            Command::SignOutEverywhere => self.account()?.sign_out_everywhere(),
            Command::Delete(password) => self.account()?.delete_account(&password),
            Command::ChangePassword { current, new } => {
                self.account()?.change_password(&current, &new)
            }
            Command::RemoveDevice(id) => {
                let account = self.account()?;
                if account.device_id()? == id {
                    return Err(Error::Invalid("the current device"));
                }
                account.remove_device(&id)?;
                self.refresh_devices()
            }
            Command::ProviderSignIn {
                server,
                device_name,
                token,
            } => self.provider_sign_in(server, device_name, token),
            Command::CreateWithProvider { invite } => self.create_with_provider(invite.as_deref()),
            Command::CancelProvider => self.cancel_provider(),
            Command::RequestJoin => self.request_join(),
            Command::UnlockWithRecovery(key) => self.unlock_with_recovery(&key),
            Command::UnlockWithPassword(password) => self.unlock_with_password(&password),
            Command::StartOver(token) => self.start_over(&token),
            Command::DeleteWithIdentity(token) => self
                .account()?
                .delete_account_with(account::Reauth::Identity(&token)),
            Command::LinkIdentity(token) => {
                self.account()?.link_identity(&token)?;
                self.refresh_devices()
            }
            Command::OpenJoin(id) => self.open_join(&id),
            Command::GrantJoin(id) => self.grant_join(&id),
            Command::DenyJoin(id) => self.deny_join(&id),
            Command::ConfirmDeletion => self.account()?.confirm_deletion(),
            Command::CancelDeletion => {
                self.account()?.cancel_deletion()?;
                self.refresh_devices()
            }
            Command::StoreKeyCopy => self.store_key_copy(),
            Command::TurnOnEndToEnd(token) => self.turn_on_end_to_end(&token),
        }
    }

    fn receive_tabs(&self) {
        let Ok(account) = self.account() else { return };
        let Ok(inbox) = account.poll_inbox() else {
            return;
        };
        let saved = {
            let mut state = lock(&self.state);
            let previous = state.mailbox.tabs.len();
            let changed = !inbox.tabs.is_empty();
            state.mailbox.replace_due(inbox.tabs);
            if changed || previous != state.mailbox.tabs.len() {
                state.view.inbox = state.mailbox.tabs.clone();
                state.view.revision = state.view.revision.wrapping_add(1);
                Some(state.mailbox.tabs.clone())
            } else {
                None
            }
        };
        if let (Some(folder), Some(tabs)) = (self.folder.as_deref(), saved) {
            let _ = send_tabs::save(folder, &account, tabs);
        }
    }

    fn acknowledge_tab(&self, id: &str) -> Result<(), Error> {
        let tab = {
            let state = lock(&self.state);
            state
                .mailbox
                .tabs
                .iter()
                .find(|item| item.tab.id == id && !item.acted)
                .map(|item| item.tab.clone())
        };
        let Some(tab) = tab else { return Ok(()) };
        let account = self.account()?;
        account.ack_tab(&tab)?;
        let tabs = {
            let mut state = lock(&self.state);
            if let Some(item) = state.mailbox.tabs.iter_mut().find(|item| item.tab.id == id) {
                item.acted = true;
            }
            state.view.inbox = state.mailbox.tabs.clone();
            state.mailbox.tabs.clone()
        };
        if let Some(folder) = self.folder.as_deref() {
            send_tabs::save(folder, &account, tabs)?;
        }
        Ok(())
    }

    fn sync_consent_is_current(&self, revision: u64) -> bool {
        lock(&self.state).consent_revision == revision
    }

    fn sync(
        &self,
        input: sync::Input,
        consent_revision: u64,
        progress: &mut dyn FnMut(sync::Output),
    ) -> account::Result<sync::Output> {
        let folder = self
            .folder
            .as_deref()
            .ok_or(Error::Invalid("profile folder"))?;
        let account = self.account()?;
        if account.device_id()? != input.device {
            return Err(Error::SignedOut);
        }
        // The sync's threads ask too, so the question stands on the shared state alone.
        let state = self.state.clone();
        let consented = move || lock(&state).consent_revision == consent_revision;
        sync::run(&account, folder, input, consented, progress)
    }

    /// What has come in so far of a sync that goes on; its end says the rest.
    fn publish_part(&self, part: &sync::Output) {
        let mut state = lock(&self.state);
        if part.has(account::Collection::Tabs) {
            state.view.other_tabs = part.other_tabs();
        }
        if part.has(account::Collection::Extensions) {
            state.view.extensions_to_install = part.suggested_extensions();
        }
        state.view.revision = state.view.revision.wrapping_add(1);
    }

    fn publish_sync(
        &self,
        result: &account::Result<sync::Output>,
        backoff: &mut account::backoff::Backoff,
    ) {
        let mut state = lock(&self.state);
        let error = match result {
            Ok(output) => {
                state.view.other_tabs = output.other_tabs();
                state.view.extensions_to_install = output.suggested_extensions();
                if let Some(last_sync) = output.last_sync {
                    state.view.last_sync = Some(last_sync);
                }
                output.error.as_ref()
            }
            Err(error) => Some(error),
        };
        let delay = if error.is_some() {
            backoff.failed().max(Duration::from_secs(5))
        } else {
            backoff.succeeded();
            match result {
                Ok(output) if output.last_sync.is_none() => Duration::ZERO,
                _ => Duration::from_secs(60),
            }
        };
        state.next_sync = Some(Instant::now() + delay);
        state.view.sync_error = error.map(Failure::for_sync);
        state.view.revision = state.view.revision.wrapping_add(1);
    }

    pub(super) fn refresh_devices(&self) -> Result<(), Error> {
        let account = self.account()?;
        // Whether the account has a password and which providers it signs in with decide what Settings offers.
        if let Ok(info) = account.info() {
            let mut state = lock(&self.state);
            state.view.password = info.password;
            state.view.key_copy = info.key_copy;
            state.view.providers = info
                .identities
                .iter()
                .map(|identity| identity.provider.clone())
                .collect();
            state.view.deletion = info.deletion.map(|deletion| DeletionView {
                status: deletion.status,
                requested_at: deletion.requested_at,
                due_at: deletion.due_at,
            });
        }
        let mut devices = account.devices()?;
        devices.sort_by(|a, b| {
            b.current
                .cmp(&a.current)
                .then_with(|| b.last_seen_at.cmp(&a.last_seen_at))
                .then_with(|| a.name.cmp(&b.name))
        });
        lock(&self.state).view.devices = devices;
        Ok(())
    }

    fn finish(&self, result: Result<(), Error>) {
        let mut state = lock(&self.state);
        if state
            .account
            .as_ref()
            .is_some_and(|account| !account.is_signed_in())
        {
            let revision = state.view.revision;
            *state = State::default();
            state.view.revision = revision;
        }
        state.view.loading = false;
        state.view.error = if self.credential_failure.load(Ordering::Acquire) {
            Some(Failure::Credentials)
        } else {
            result.err().map(Failure::from)
        };
        state.view.revision = state.view.revision.wrapping_add(1);
    }
}
