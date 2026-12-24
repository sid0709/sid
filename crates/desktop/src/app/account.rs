//! One account worker per regular profile. The interface sees a snapshot with no credentials;
//! key derivation, HTTP and the credential store run on the worker.

mod approvals;
pub(crate) mod chrome;
mod commands;
mod credentials;
mod provider;
mod send_tabs;
pub(crate) mod sync;
mod worker;

pub(crate) use approvals::{ApprovalView, JoinView};
pub(crate) use commands::{Command, Failure, GooglePurpose, identifier, server_address};
pub(crate) use provider::{JoinStatus, PendingView, SignupView};
pub(crate) use send_tabs::InboxTab;
use worker::Worker;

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
    pub(crate) extensions_to_install: Vec<sync::SyncedExtension>,
    pub(crate) inbox: Vec<InboxTab>,
    /// Whether the signed-in account has a password, and the identity providers it signs in with.
    pub(crate) password: bool,
    pub(crate) providers: Vec<String>,
    /// A Google sign-in in progress: the sign-up offered, or this device waiting for the account key.
    pub(crate) signup: Option<SignupView>,
    pub(crate) pending: Option<PendingView>,
    /// Other devices asking for the account key, and this device's answer in progress.
    pub(crate) join_requests: Vec<JoinView>,
    pub(crate) approval: Option<ApprovalView>,
    /// A deletion of the account asked for on the website with Google alone, waiting.
    pub(crate) deletion: Option<DeletionView>,
    /// Whether the server keeps a copy of the account key (end-to-end encryption off); none when it keeps none
    /// for anyone, or has not said yet.
    pub(crate) key_copy: Option<bool>,
    /// This computer made the account, or its keys: the first question about sync says where the key goes.
    pub(crate) created_here: bool,
}

/// A deletion that waits: for this device's confirmation (`confirm`) or until `due_at` (`scheduled`).
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct DeletionView {
    pub(crate) status: String,
    pub(crate) requested_at: u64,
    pub(crate) due_at: Option<u64>,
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
    flow: provider::Flow,
    approvals: approvals::Approvals,
    /// An event said a deletion was asked for or cancelled.
    deletion_due: bool,
    /// The deletion a window asked about already (its request time), so that one prompt shows per request.
    deletion_prompted: Option<u64>,
    /// Synced extensions the engine was asked to install since Sid started. Not kept: one that
    /// did not come (no network, the Store busy) is asked for again after the next start.
    asked_extensions: std::collections::HashSet<String>,
    /// A new recovery key waits to be shown at once (end-to-end encryption was turned on).
    prompt_recovery: bool,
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
            sender: commands.clone(),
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
            view.join_requests.clear();
            view.approval = None;
            view.deletion = None;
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

    /// Whether a new recovery key waits to be shown at once; true only the first time asked.
    pub(crate) fn take_recovery_prompt(&self) -> bool {
        std::mem::take(&mut lock(&self.0.state).prompt_recovery)
    }

    pub(crate) fn extension_asked(&self, id: &str) -> bool {
        lock(&self.0.state).asked_extensions.contains(id)
    }

    pub(crate) fn mark_extension_asked(&self, id: String) {
        lock(&self.0.state).asked_extensions.insert(id);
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
        let (reply, receiver) = futures::channel::mpsc::unbounded();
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

    /// A deletion that asks for this device's confirmation, once per request, for the window in front to ask about.
    pub(crate) fn take_deletion_prompt(&self) -> Option<DeletionView> {
        let mut state = lock(&self.0.state);
        let deletion = state
            .view
            .deletion
            .clone()
            .filter(|deletion| deletion.status == "confirm")?;
        if state.deletion_prompted == Some(deletion.requested_at) {
            return None;
        }
        state.deletion_prompted = Some(deletion.requested_at);
        Some(deletion)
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
        futures::channel::mpsc::UnboundedSender<SyncUpdate>,
    ),
    Applied(sync::Applied),
    /// The waiting thread took the key a device granted.
    Joined(Box<Account>),
    /// The asking device revealed its nonce: this device's answer can show its code.
    ApprovalCode(Box<account::Approval>, String),
    ApprovalClosed(String),
}

/// What a running sync tells the window that asked for it.
pub(crate) enum SyncUpdate {
    /// Something came in; the sync goes on.
    Part(sync::Output),
    Done(account::Result<sync::Output>),
}

pub(crate) struct SyncTicket {
    service: AccountService,
    pub(crate) receiver: futures::channel::mpsc::UnboundedReceiver<SyncUpdate>,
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

fn lock<T>(mutex: &Mutex<T>) -> MutexGuard<'_, T> {
    mutex.lock().unwrap_or_else(|error| error.into_inner())
}

#[cfg(test)]
mod tests;
