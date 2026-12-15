//! What a Google sign-in leads to on iPhone and iPad (`sid-server/docs/federated-sign-in.md` 4.2–4.4): the offer to
//! make an account, or this device in the account without its key, waiting for it from another device of the account
//! (the person matches the codes both show), the recovery key or the password.

use account::{IdentityToken, JoinProgress, JoinRequest, PendingDevice, ProviderSignIn, Signup};

use super::*;

/// What a provider sign-in led to.
#[derive(uniffi::Enum)]
pub enum MobileProviderOutcome {
    /// No account uses this Google account yet: ask the person, then `google_create`.
    SignUp { email: Option<String> },
    /// This device is signed in with the key. `recovery_key` is set when it just made the account's keys (an account
    /// made on the website): show it once.
    SignedIn { recovery_key: Option<String> },
    /// This device is in the account without the key: `join_request` asks the other devices for it, or the person
    /// types the recovery key or, if the account has one, the password.
    Waiting {
        email: Option<String>,
        password: bool,
        recovery: bool,
    },
}

/// How the request for the key stands after a wait.
#[derive(uniffi::Enum)]
pub enum MobileJoinProgress {
    /// Nobody opened it yet, or the codes are on screen and the other device's person has not answered.
    Waiting,
    /// Another device opened the request: show these six digits, which that device shows too.
    Code {
        code: String,
    },
    /// The key arrived: this device is signed in.
    Joined,
    Denied,
    Expired,
}

/// What a provider sign-in left to do. Every call borrows the pending device: one thread may wait on the request while
/// the person picks another way on another.
#[derive(Default)]
pub(super) struct Flow {
    signup: Option<Arc<Signup>>,
    pending: Option<Arc<PendingDevice>>,
    request: Option<JoinRequest>,
}

#[uniffi::export]
impl MobileAccount {
    /// Makes the account the Google sign-in offered, with `invite` when the server asks for one (blank is none).
    /// Returns the recovery key to show once. A refused invite leaves the offer to try again: the server checks it
    /// before it spends the ten-minute ticket. Call off the UI thread.
    pub fn google_create(&self, invite: String) -> Result<String, SyncError> {
        self.ensure_enabled()?;
        let signup = lock(&self.flow)
            .signup
            .clone()
            .ok_or_else(|| failed("no sign-up to finish"))?;
        let mut guard = lock(&self.session);
        if guard.is_some() {
            return Err(failed("already signed in"));
        }
        let made = signup
            .create_with_invite(invite_code(&invite).as_deref())
            .map_err(error)?;
        lock(&self.flow).signup = None;
        self.install(&mut guard, made.account)?;
        Ok(made.recovery_key)
    }

    /// Asks the account's other devices for the key; then call `join_wait` until it is `Joined` or over. A request
    /// asked before is withdrawn. Call off the UI thread.
    pub fn join_request(&self) -> Result<(), SyncError> {
        let pending = self.pending()?;
        if let Some(earlier) = lock(&self.flow).request.take() {
            let _ = pending.withdraw_join(&earlier.id);
        }
        let request = pending.request_join().map_err(error)?;
        lock(&self.flow).request = Some(request);
        Ok(())
    }

    /// Waits up to `wait_seconds` (at most 30) for the request to move on. On `Joined` this device is signed in.
    /// Call off the UI thread.
    pub fn join_wait(&self, wait_seconds: u32) -> Result<MobileJoinProgress, SyncError> {
        let pending = self.pending()?;
        let mut request = lock(&self.flow)
            .request
            .take()
            .ok_or_else(|| failed("no request for the key"))?;
        let progress = pending.wait_for_join(&mut request, wait_seconds.into());
        let current = |flow: &Flow| {
            flow.pending
                .as_ref()
                .is_some_and(|now| Arc::ptr_eq(now, &pending))
        };
        let mut guard = lock(&self.session);
        let mut flow = lock(&self.flow);
        // The person may have taken another way while this waited: then the request is over here.
        if !current(&flow) || guard.is_some() {
            return Err(failed("cancelled"));
        }
        match progress {
            Ok(JoinProgress::Granted) => {
                let account = pending.finish_join(&request).map_err(error)?;
                *flow = Flow::default();
                drop(flow);
                self.install(&mut guard, account)?;
                Ok(MobileJoinProgress::Joined)
            }
            Ok(JoinProgress::Waiting) => {
                flow.request = Some(request);
                Ok(MobileJoinProgress::Waiting)
            }
            Ok(JoinProgress::Code(code)) => {
                flow.request = Some(request);
                Ok(MobileJoinProgress::Code { code })
            }
            Ok(JoinProgress::Denied) => Ok(MobileJoinProgress::Denied),
            Ok(JoinProgress::Expired) => Ok(MobileJoinProgress::Expired),
            Err(problem) => {
                flow.request = Some(request);
                Err(error(problem))
            }
        }
    }

    /// Opens the account with its recovery key instead. Call off the UI thread.
    pub fn unlock_with_recovery_key(&self, recovery_key: String) -> Result<(), SyncError> {
        let recovery_key = Zeroizing::new(recovery_key);
        let pending = self.pending()?;
        let account = pending
            .unlock_with_recovery_key(&recovery_key)
            .map_err(error)?;
        self.finish_pending(&pending, account)
    }

    /// Opens the account with its password instead (an account that has one). Call off the UI thread.
    pub fn unlock_with_password(&self, password: String) -> Result<(), SyncError> {
        let password = Zeroizing::new(password);
        let pending = self.pending()?;
        let account = pending.unlock_with_password(&password).map_err(error)?;
        self.finish_pending(&pending, account)
    }

    /// Stops a Google sign-in that waits for the person's yes or for the key: the device leaves the account.
    /// Call off the UI thread.
    pub fn provider_cancel(&self) -> Result<(), SyncError> {
        lock(&self.google).take();
        let flow = std::mem::take(&mut *lock(&self.flow));
        let Some(pending) = flow.pending else {
            return Ok(());
        };
        if let Some(request) = flow.request {
            let _ = pending.withdraw_join(&request.id);
        }
        pending.sign_out().map_err(error)
    }
}

impl MobileAccount {
    /// Signs this device in with a provider's token and says what it led to.
    pub(super) fn provider_sign_in(
        &self,
        server: &str,
        token: &IdentityToken,
    ) -> Result<MobileProviderOutcome, SyncError> {
        self.ensure_enabled()?;
        let mut guard = lock(&self.session);
        if guard.is_some() {
            return Err(failed("already signed in"));
        }
        // An earlier sign-in that was never finished leaves the account first.
        let earlier = std::mem::take(&mut *lock(&self.flow));
        if let Some(pending) = earlier.pending {
            let _ = pending.sign_out();
        }
        match Account::sign_in_with_provider(self.config(server)?, token).map_err(error)? {
            ProviderSignIn::NoAccount(signup) => {
                let email = signup.email().map(str::to_owned);
                lock(&self.flow).signup = Some(Arc::from(signup));
                Ok(MobileProviderOutcome::SignUp { email })
            }
            ProviderSignIn::Pending(pending) => {
                if !pending.account_has_keys() {
                    // An account made on the website: this device makes its keys, and shows the recovery key once.
                    let made = pending.make_keys().map_err(error)?;
                    self.install(&mut guard, made.account)?;
                    return Ok(MobileProviderOutcome::SignedIn {
                        recovery_key: Some(made.recovery_key),
                    });
                }
                let outcome = MobileProviderOutcome::Waiting {
                    email: pending.email().map(str::to_owned),
                    password: pending.account_has_password(),
                    recovery: pending.account_has_recovery_key(),
                };
                lock(&self.flow).pending = Some(Arc::from(pending));
                Ok(outcome)
            }
        }
    }

    fn pending(&self) -> Result<Arc<PendingDevice>, SyncError> {
        lock(&self.flow)
            .pending
            .clone()
            .ok_or_else(|| failed("no sign-in waits for the key"))
    }

    /// The key arrived another way: the request for it is withdrawn and the account is this device's.
    fn finish_pending(
        &self,
        pending: &Arc<PendingDevice>,
        account: Account,
    ) -> Result<(), SyncError> {
        let mut guard = lock(&self.session);
        if guard.is_some() {
            return Err(failed("already signed in"));
        }
        let flow = std::mem::take(&mut *lock(&self.flow));
        if let Some(request) = flow.request {
            let _ = pending.withdraw_join(&request.id);
        }
        self.install(&mut guard, account)
    }
}
