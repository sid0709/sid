//! Signing in with Google or Microsoft on this computer (`sid-server/docs/federated-sign-in.md` 4.1 to 4.5): the sign-up offered for
//! an identity with no account, and a device that waits for the account key. A thread of its own waits on the join
//! request, so that the worker stays free for the other ways to the key (the recovery key, the password, starting over).

use std::sync::{Weak, atomic::AtomicBool};

use account::{IdentityToken, JoinProgress, JoinRequest, PendingDevice, ProviderSignIn, Signup};

use super::*;
use crate::services::sign_in::Provider;

/// What the interface shows while a provider sign-in waits for the account key.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct PendingView {
    /// The provider this computer signed in with, which starting over signs in with again.
    pub(crate) provider: Provider,
    pub(crate) email: Option<String>,
    pub(crate) password: bool,
    pub(crate) recovery: bool,
    /// The six digits to compare with the other device, once one opened the request.
    pub(crate) code: Option<String>,
    pub(crate) status: JoinStatus,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum JoinStatus {
    /// Waiting for one of the account's devices to open the request.
    Waiting,
    /// A device opened it: the code is on both screens.
    Showing,
    Denied,
    Expired,
    /// The server could not be reached for a while; ask again.
    Unreachable,
}

/// The sign-up offered for an identity that has no account yet.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct SignupView {
    pub(crate) provider: Provider,
    pub(crate) email: Option<String>,
}

/// The provider sign-in in progress, kept by the worker.
#[derive(Default)]
pub(super) struct Flow {
    signup: Option<Arc<Signup>>,
    pending: Option<Arc<PendingDevice>>,
    request: Option<String>,
    stop: Option<Arc<AtomicBool>>,
}

impl Flow {
    fn stop_waiting(&mut self) {
        if let Some(stop) = self.stop.take() {
            stop.store(true, Ordering::Release);
        }
    }
}

fn bump(state: &mut State) {
    state.view.revision = state.view.revision.wrapping_add(1);
}

impl Worker {
    pub(super) fn provider_sign_in(
        &self,
        server: String,
        device_name: String,
        token: IdentityToken,
    ) -> Result<(), Error> {
        if self.account().is_ok() {
            return Err(Error::Invalid("already signed in"));
        }
        self.cancel_provider()?;
        let mut config = self.config(&server);
        if !device_name.is_empty() {
            config.device.name = device_name;
        }
        let provider = Provider::from_name(&token.provider).unwrap_or(Provider::Google);
        match Account::sign_in_with_provider(config, &token)? {
            ProviderSignIn::NoAccount(signup) => {
                let signup: Arc<Signup> = Arc::from(signup);
                // As with a Google account in Chrome, the first sign-in makes the Sid account at once. A server that
                // asks for an invite code refuses it without spending the sign-up, which then stays on screen for the
                // code, with the server's answer.
                match signup.create_with_invite(None) {
                    Ok(made) => {
                        self.install(made.account, Some(Zeroizing::new(made.recovery_key)));
                        self.made_here();
                        self.refresh_devices()
                    }
                    Err(error) => {
                        let email = signup.email().map(str::to_owned);
                        let mut state = lock(&self.state);
                        state.flow.signup = Some(signup);
                        state.view.signup = Some(SignupView { provider, email });
                        bump(&mut state);
                        Err(error)
                    }
                }
            }
            ProviderSignIn::Pending(pending) => {
                let pending: Arc<PendingDevice> = Arc::from(pending);
                if !pending.account_has_keys() {
                    // An account made on the website: this device makes its keys, and shows the recovery key once.
                    let made = pending.make_keys()?;
                    self.install(made.account, Some(Zeroizing::new(made.recovery_key)));
                    self.made_here();
                    return self.refresh_devices();
                }
                // End-to-end encryption off: the sign-in was all it takes. A copy that cannot be taken leaves the
                // other ways to the key.
                if pending.account_has_key_copy() {
                    match pending.unlock_with_key_copy() {
                        Ok(account) => return self.joined(account, None),
                        Err(error) => eprintln!("Sid: the kept key could not be taken: {error}"),
                    }
                }
                {
                    let mut state = lock(&self.state);
                    state.view.pending = Some(PendingView {
                        provider,
                        email: pending.email().map(str::to_owned),
                        password: pending.account_has_password(),
                        recovery: pending.account_has_recovery_key(),
                        code: None,
                        status: JoinStatus::Waiting,
                    });
                    state.flow.pending = Some(pending);
                    bump(&mut state);
                }
                self.request_join()
            }
        }
    }

    /// Makes the account. A refused invite (or another failure) leaves the offer on screen to try again: the server
    /// checks the invite before it spends the ten-minute ticket.
    pub(super) fn create_with_provider(&self, invite: Option<&str>) -> Result<(), Error> {
        let signup = lock(&self.state)
            .flow
            .signup
            .clone()
            .ok_or(Error::Invalid("no sign-up to finish"))?;
        let made = signup.create_with_invite(invite)?;
        {
            let mut state = lock(&self.state);
            state.flow.signup = None;
            state.view.signup = None;
        }
        self.install(made.account, Some(Zeroizing::new(made.recovery_key)));
        self.made_here();
        self.refresh_devices()
    }

    /// This computer made the account or its keys.
    fn made_here(&self) {
        lock(&self.state).view.created_here = true;
    }

    /// End-to-end encryption off: the server keeps a copy of the key, and new devices need only the sign-in. A new
    /// account's recovery key, still waiting to be shown, is then not needed.
    pub(super) fn store_key_copy(&self) -> Result<(), Error> {
        self.account()?.store_key_copy()?;
        {
            let mut state = lock(&self.state);
            state.recovery = None;
            state.view.pending_recovery = false;
        }
        self.refresh_devices()
    }

    /// End-to-end encryption on: a fresh sign-in vouches for a new recovery key, which is shown at once, and then
    /// the server's copy of the account key goes.
    pub(super) fn turn_on_end_to_end(&self, token: &IdentityToken) -> Result<(), Error> {
        let account = self.account()?;
        let recovery = account.rotate_recovery_key_with(account::Reauth::Identity(token))?;
        {
            let mut state = lock(&self.state);
            state.recovery = Some(Zeroizing::new(recovery));
            state.view.pending_recovery = true;
            state.prompt_recovery = true;
        }
        account.delete_key_copy()?;
        self.refresh_devices()
    }

    fn pending(&self) -> Result<Arc<PendingDevice>, Error> {
        lock(&self.state)
            .flow
            .pending
            .clone()
            .ok_or(Error::Invalid("no sign-in waits for the key"))
    }

    /// Asks the account's other devices for the key, and starts waiting for one of them.
    pub(super) fn request_join(&self) -> Result<(), Error> {
        let pending = self.pending()?;
        let request = pending.request_join()?;
        let stop = Arc::new(AtomicBool::new(false));
        {
            let mut state = lock(&self.state);
            state.flow.stop_waiting();
            state.flow.request = Some(request.id.clone());
            state.flow.stop = Some(stop.clone());
            if let Some(view) = state.view.pending.as_mut() {
                view.status = JoinStatus::Waiting;
                view.code = None;
            }
            bump(&mut state);
        }
        let (target, sender) = (Arc::downgrade(&self.state), self.sender.clone());
        std::thread::Builder::new()
            .name("sid-account-join".into())
            .spawn(move || wait_for_key(&pending, request, &stop, &target, &sender))
            .map(|_| ())
            .map_err(|_| Error::Invalid("could not wait for the other device"))
    }

    pub(super) fn unlock_with_recovery(&self, key: &str) -> Result<(), Error> {
        let pending = self.pending()?;
        let account = pending.unlock_with_recovery_key(key)?;
        self.joined(account, Some(&pending))
    }

    pub(super) fn unlock_with_password(&self, password: &str) -> Result<(), Error> {
        let pending = self.pending()?;
        let account = pending.unlock_with_password(password)?;
        self.joined(account, Some(&pending))
    }

    pub(super) fn start_over(&self, token: &IdentityToken) -> Result<(), Error> {
        let pending = self.pending()?;
        let made = pending.start_over(token)?;
        self.end_flow(None);
        self.install(made.account, Some(Zeroizing::new(made.recovery_key)));
        self.refresh_devices()
    }

    /// The device holds the key now: it becomes the account. A request still open is withdrawn.
    pub(super) fn joined(
        &self,
        account: Account,
        pending: Option<&PendingDevice>,
    ) -> Result<(), Error> {
        self.end_flow(pending);
        self.install(account, None);
        self.refresh_devices()
    }

    fn end_flow(&self, withdraw_with: Option<&PendingDevice>) {
        let request = {
            let mut state = lock(&self.state);
            state.flow.stop_waiting();
            state.flow.signup = None;
            state.flow.pending = None;
            state.view.signup = None;
            state.view.pending = None;
            bump(&mut state);
            state.flow.request.take()
        };
        if let (Some(pending), Some(id)) = (withdraw_with, request) {
            let _ = pending.withdraw_join(&id);
        }
    }

    /// Gives up the sign-in: the offered sign-up, or the device without the key (it is signed out).
    pub(super) fn cancel_provider(&self) -> Result<(), Error> {
        let pending = lock(&self.state).flow.pending.clone();
        self.end_flow(pending.as_deref());
        if let Some(pending) = pending {
            let _ = pending.sign_out();
        }
        Ok(())
    }
}

/// The waiting thread: shows the code when a device opens the request, and takes the key when it grants it.
fn wait_for_key(
    pending: &PendingDevice,
    mut request: JoinRequest,
    stop: &AtomicBool,
    target: &Weak<Mutex<State>>,
    sender: &SyncSender<Message>,
) {
    let mut failures = 0;
    while !stop.load(Ordering::Acquire) {
        let progress = pending.wait_for_join(&mut request, 20);
        if stop.load(Ordering::Acquire) {
            return;
        }
        let Some(state) = target.upgrade() else {
            return;
        };
        let status = match progress {
            Ok(JoinProgress::Waiting) => {
                failures = 0;
                continue;
            }
            Ok(JoinProgress::Code(code)) => {
                failures = 0;
                let mut state = lock(&state);
                if let Some(view) = state.view.pending.as_mut() {
                    view.code = Some(code);
                    view.status = JoinStatus::Showing;
                }
                bump(&mut state);
                continue;
            }
            Ok(JoinProgress::Granted) => match pending.finish_join(&request) {
                Ok(account) => {
                    let _ = sender.send(Message::Joined(Box::new(account)));
                    return;
                }
                Err(error) => {
                    lock(&state).view.error = Some(Failure::from(error));
                    JoinStatus::Denied
                }
            },
            Ok(JoinProgress::Denied) => JoinStatus::Denied,
            Ok(JoinProgress::Expired) => JoinStatus::Expired,
            Err(Error::SignedOut) => {
                let mut state = lock(&state);
                state.view.pending = None;
                state.view.error = Some(Failure::from(Error::SignedOut));
                bump(&mut state);
                return;
            }
            Err(_) if failures < 5 => {
                failures += 1;
                std::thread::sleep(Duration::from_secs(2));
                continue;
            }
            Err(_) => JoinStatus::Unreachable,
        };
        let mut state = lock(&state);
        if let Some(view) = state.view.pending.as_mut() {
            view.status = status;
            view.code = None;
        }
        bump(&mut state);
        return;
    }
}
