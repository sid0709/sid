//! One account worker per regular profile. The interface sees a snapshot with no credentials;
//! key derivation, HTTP and the credential store run on the worker.

mod commands;
mod credentials;
mod send_tabs;
pub(crate) mod sync;

pub(crate) use commands::{Command, Failure, server_address};
pub(crate) use send_tabs::InboxTab;

use std::{
    collections::HashMap,
    path::{Path, PathBuf},
    sync::{
        Arc, Mutex, MutexGuard, OnceLock,
        atomic::{AtomicBool, Ordering},
        mpsc::{self, Receiver, RecvTimeoutError, SyncSender},
    },
    time::{Duration, Instant},
};

use account::{Account, AccountConfig, DeviceEntry, Error, transport::Transport};
use zeroize::Zeroizing;

const DEVICES_INTERVAL: Duration = Duration::from_secs(5 * 60);
const COMMAND_LIMIT: usize = 16;

type Services = Mutex<HashMap<PathBuf, AccountService>>;
static SERVICES: OnceLock<Services> = OnceLock::new();

#[derive(Clone)]
pub(crate) struct AccountService(Arc<Service>);

struct Service {
    commands: SyncSender<Message>,
    state: Arc<Mutex<State>>,
}

#[derive(Clone, Default)]
pub(crate) struct View {
    pub(crate) revision: u64,
    pub(crate) loading: bool,
    pub(crate) email: Option<String>,
    pub(crate) server: String,
    pub(crate) devices: Vec<DeviceEntry>,
    pub(crate) pending_recovery: bool,
    pub(crate) error: Option<Failure>,
    pub(crate) syncing: bool,
    pub(crate) last_sync: Option<u64>,
    pub(crate) sync_error: Option<Failure>,
    pub(crate) other_tabs: Vec<sync::RemoteDevice>,
    pub(crate) extensions_to_install: Vec<String>,
    pub(crate) inbox: Vec<InboxTab>,
}

#[derive(Default)]
struct State {
    view: View,
    account: Option<Arc<Account>>,
    recovery: Option<Zeroizing<String>>,
    next_sync: Option<Instant>,
    consent_revision: u64,
    inbox_due: bool,
    mailbox: send_tabs::Mailbox,
}

pub(crate) fn for_profile(folder: &Path, device_name: &str) -> Option<AccountService> {
    if !engine_cef::allows_sync() || !super::policy::current().allows_sync() {
        return None;
    }
    let mut services = lock(SERVICES.get_or_init(Services::default));
    if let Some(service) = services.get(folder) {
        return Some(service.clone());
    }
    let service = AccountService::start(
        Arc::new(credentials::System(folder.into())),
        device_name.into(),
        None,
        Some(folder.to_owned()),
    )?;
    services.insert(folder.into(), service.clone());
    Some(service)
}

impl AccountService {
    fn start(
        credentials: Arc<dyn credentials::Credentials>,
        device_name: String,
        transport: Option<Arc<dyn Transport>>,
        folder: Option<PathBuf>,
    ) -> Option<Self> {
        let (commands, receiver) = mpsc::sync_channel(COMMAND_LIMIT);
        let state = Arc::new(Mutex::new(State {
            view: View {
                loading: true,
                ..View::default()
            },
            ..State::default()
        }));
        let worker = Worker {
            credentials,
            device_name,
            state: state.clone(),
            transport,
            folder,
            credential_failure: Arc::new(AtomicBool::new(false)),
        };
        std::thread::Builder::new()
            .name("sid-account".into())
            .spawn(move || worker.run(receiver))
            .ok()?;
        Some(Self(Arc::new(Service { commands, state })))
    }

    pub(crate) fn view(&self) -> View {
        let state = lock(&self.0.state);
        let mut view = state.view.clone();
        if state
            .account
            .as_ref()
            .is_none_or(|account| !account.is_signed_in())
        {
            view.email = None;
            view.devices.clear();
            view.inbox.clear();
            view.other_tabs.clear();
            view.extensions_to_install.clear();
        }
        view
    }

    pub(crate) fn revision(&self) -> u64 {
        lock(&self.0.state).view.revision
    }

    pub(crate) fn signed_in_account(&self) -> Option<Arc<Account>> {
        lock(&self.0.state)
            .account
            .clone()
            .filter(|account| account.is_signed_in())
    }

    pub(crate) fn send(&self, command: Command) -> bool {
        self.0.commands.try_send(Message::Request(command)).is_ok()
    }

    pub(crate) fn begin_sync(
        &self,
        input: impl FnOnce() -> sync::Input,
        manual: bool,
    ) -> Option<SyncTicket> {
        let mut state = lock(&self.0.state);
        if state.view.syncing
            || (!manual && state.next_sync.is_some_and(|next| next > Instant::now()))
        {
            return None;
        }
        let consent_revision = state.consent_revision;
        state.view.syncing = true;
        state.view.revision = state.view.revision.wrapping_add(1);
        drop(state);
        let (reply, receiver) = futures::channel::oneshot::channel();
        let ticket = SyncTicket {
            service: self.clone(),
            receiver,
        };
        self.0
            .commands
            .try_send(Message::Sync(Box::new(input()), consent_revision, reply))
            .ok()?;
        Some(ticket)
    }

    pub(crate) fn sync_consent_changed(&self) {
        let mut state = lock(&self.0.state);
        state.consent_revision = state.consent_revision.wrapping_add(1);
        state.next_sync = None;
    }

    pub(crate) fn nudge_sync(&self) {
        let mut state = lock(&self.0.state);
        // Preserve a failure backoff while letting fresh edits reach a healthy server sooner.
        if state.view.sync_error.is_none() {
            state.next_sync = None;
        }
    }

    pub(crate) fn inbox_unread(&self) -> usize {
        lock(&self.0.state)
            .mailbox
            .tabs
            .iter()
            .filter(|item| !item.acted)
            .count()
    }

    pub(crate) fn take_tab_system_notice(&self) -> Option<account::sendtab::ReceivedTab> {
        lock(&self.0.state).mailbox.notification()
    }

    pub(crate) fn take_tab_toast(&self) -> Option<account::sendtab::ReceivedTab> {
        lock(&self.0.state).mailbox.toast()
    }

    pub(crate) fn recovery_key(&self) -> Option<Zeroizing<String>> {
        lock(&self.0.state).recovery.clone()
    }

    pub(crate) fn saved_recovery_key(&self) {
        let mut state = lock(&self.0.state);
        state.recovery = None;
        state.view.pending_recovery = false;
        state.view.revision = state.view.revision.wrapping_add(1);
    }
}

enum Message {
    Request(Command),
    Sync(
        Box<sync::Input>,
        u64,
        futures::channel::oneshot::Sender<account::Result<sync::Output>>,
    ),
    Applied(sync::Applied),
}

pub(crate) struct SyncTicket {
    service: AccountService,
    pub(crate) receiver: futures::channel::oneshot::Receiver<account::Result<sync::Output>>,
}

impl SyncTicket {
    pub(crate) fn applied(&self, result: sync::Applied) {
        let _ = self.service.0.commands.try_send(Message::Applied(result));
    }
}

impl Drop for SyncTicket {
    fn drop(&mut self) {
        let mut state = lock(&self.service.0.state);
        state.view.syncing = false;
        state.view.revision = state.view.revision.wrapping_add(1);
    }
}

struct Worker {
    folder: Option<PathBuf>,
    credentials: Arc<dyn credentials::Credentials>,
    device_name: String,
    state: Arc<Mutex<State>>,
    transport: Option<Arc<dyn Transport>>,
    credential_failure: Arc<AtomicBool>,
}

impl Worker {
    fn run(self, receiver: Receiver<Message>) {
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
                    let result = self.refresh_devices();
                    self.finish(result);
                    next_devices = Instant::now() + DEVICES_INTERVAL;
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
                    let result = self.sync(*input, consent_revision);
                    self.publish_sync(&result, &mut backoff);
                    let _ = reply.send(result);
                }
                Ok(Message::Applied(applied)) => {
                    if let (Ok(account), Some(folder)) = (self.account(), self.folder.as_deref()) {
                        let _ = sync::remember(&account, folder, applied);
                    }
                }
                Err(RecvTimeoutError::Timeout) => {}
                Err(RecvTimeoutError::Disconnected) => return,
            }
        }
    }

    fn config(&self, server: &str) -> AccountConfig {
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
        self.refresh_devices()
    }

    fn install(&self, account: Account, key: Option<Zeroizing<String>>) {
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

    fn account(&self) -> Result<Arc<Account>, Error> {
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

    fn sync(&self, input: sync::Input, consent_revision: u64) -> account::Result<sync::Output> {
        let folder = self
            .folder
            .as_deref()
            .ok_or(Error::Invalid("profile folder"))?;
        let account = self.account()?;
        if account.device_id()? != input.device {
            return Err(Error::SignedOut);
        }
        sync::run(&account, folder, input, || {
            self.sync_consent_is_current(consent_revision)
        })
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

    fn refresh_devices(&self) -> Result<(), Error> {
        let mut devices = self.account()?.devices()?;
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

fn lock<T>(mutex: &Mutex<T>) -> MutexGuard<'_, T> {
    mutex.lock().unwrap_or_else(|error| error.into_inner())
}

#[cfg(test)]
mod tests;
