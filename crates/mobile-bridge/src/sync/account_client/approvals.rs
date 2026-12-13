//! What this device answers for the account (`sid-server/docs/federated-sign-in.md` 4.3, 4.6): another device's request
//! for the key, and a deletion asked for on the website. Nothing here asks the person: the app grants a request or
//! confirms a deletion only after its own sheet and Face ID or Touch ID.

use account::ApprovalProgress;

use super::*;

/// A request from a device that asks for the account key.
#[derive(uniffi::Record)]
pub struct MobileJoinRequest {
    pub id: String,
    pub device_name: String,
    pub platform: String,
    /// Seconds since the Unix epoch.
    pub created_at: u64,
    pub expires_at: u64,
    /// Another device of the account is answering it already.
    pub taken: bool,
}

/// How an answer stands after a wait.
#[derive(uniffi::Enum)]
pub enum MobileApprovalProgress {
    /// The asking device has not shown its code yet.
    Waiting,
    /// Show these six digits: the person grants only when the asking device shows the same.
    Code { code: String },
    /// The request is over (`granted`, `denied` or `expired`), here or on another device.
    Closed { state: String },
}

/// A deletion of the account that waits: for this device's confirmation (`confirm`) or until `due_at` (`scheduled`).
#[derive(uniffi::Record)]
pub struct MobileDeletion {
    pub status: String,
    /// Seconds since the Unix epoch.
    pub requested_at: u64,
    pub due_at: Option<u64>,
    pub expires_at: u64,
}

#[uniffi::export]
impl MobileAccount {
    /// Other devices' requests for the key that wait for an answer. Call off the UI thread.
    pub fn join_requests(&self) -> Result<Vec<MobileJoinRequest>, SyncError> {
        let entries = self.signed_account()?.join_requests().map_err(error)?;
        Ok(entries
            .into_iter()
            .map(|entry| MobileJoinRequest {
                id: entry.id,
                device_name: safe_title(&entry.device_name),
                platform: entry.platform,
                created_at: entry.created_at,
                expires_at: entry.expires_at,
                taken: entry.taken,
            })
            .collect())
    }

    /// Opens a request: this device gives its nonce and a one-time key. Then `approval_wait` for the code.
    /// Call off the UI thread.
    pub fn approval_open(&self, request_id: String) -> Result<(), SyncError> {
        let account = self.signed_account()?;
        let entry = account
            .join_requests()
            .map_err(error)?
            .into_iter()
            .find(|entry| entry.id == request_id)
            .ok_or_else(|| failed("the request is over"))?;
        let approval = account.begin_approval(entry).map_err(error)?;
        lock(&self.approvals).insert(request_id, approval);
        Ok(())
    }

    /// Waits up to `wait_seconds` (at most 30) for the asking device to show its code. Call off the UI thread.
    pub fn approval_wait(
        &self,
        request_id: String,
        wait_seconds: u32,
    ) -> Result<MobileApprovalProgress, SyncError> {
        let account = self.signed_account()?;
        let mut approval = lock(&self.approvals)
            .remove(&request_id)
            .ok_or_else(|| failed("the request is not open here"))?;
        match account.approval_code(&mut approval, wait_seconds.into()) {
            Ok(ApprovalProgress::Closed(state)) => Ok(MobileApprovalProgress::Closed { state }),
            Ok(ApprovalProgress::Waiting) => {
                lock(&self.approvals).insert(request_id, approval);
                Ok(MobileApprovalProgress::Waiting)
            }
            Ok(ApprovalProgress::Code(code)) => {
                lock(&self.approvals).insert(request_id, approval);
                Ok(MobileApprovalProgress::Code { code })
            }
            // A device whose nonce does not match its commitment is not answered again from here.
            Err(problem @ (Error::Protocol(_) | Error::Crypto(_))) => Err(error(problem)),
            Err(problem) => {
                lock(&self.approvals).insert(request_id, approval);
                Err(error(problem))
            }
        }
    }

    /// Hands the key to the asking device. Call only after the person saw the same code on both devices and passed
    /// Face ID or Touch ID. Call off the UI thread.
    pub fn approval_grant(&self, request_id: String) -> Result<(), SyncError> {
        let account = self.signed_account()?;
        let approval = lock(&self.approvals)
            .remove(&request_id)
            .ok_or_else(|| failed("the request is not open here"))?;
        account.grant_join(&approval).map_err(error)
    }

    /// Refuses a request. Call off the UI thread.
    pub fn approval_deny(&self, request_id: String) -> Result<(), SyncError> {
        lock(&self.approvals).remove(&request_id);
        self.signed_account()?.deny_join(&request_id).map_err(error)
    }

    /// A deletion of the account that waits, if any. Call off the UI thread.
    pub fn deletion(&self) -> Result<Option<MobileDeletion>, SyncError> {
        let waiting = self.signed_account()?.deletion().map_err(error)?;
        Ok(waiting.map(|deletion| MobileDeletion {
            status: deletion.status,
            requested_at: deletion.requested_at,
            due_at: deletion.due_at,
            expires_at: deletion.expires_at,
        }))
    }

    /// Says yes to a waiting deletion: the account and everything the server holds for it go now, and this device is
    /// signed out. What is on it stays. Call only after the person's yes and Face ID or Touch ID; off the UI thread.
    pub fn confirm_deletion(&self) -> Result<(), SyncError> {
        self.operate(|device| device.sync.account().confirm_deletion())
    }

    /// Keeps the account: the waiting deletion is cancelled. Call off the UI thread.
    pub fn cancel_deletion(&self) -> Result<(), SyncError> {
        self.operate(|device| device.sync.account().cancel_deletion())
    }
}

impl MobileAccount {
    /// The signed-in account, for a call that may wait: the session is not held meanwhile.
    fn signed_account(&self) -> Result<Account, SyncError> {
        self.ensure_enabled()?;
        lock(&self.session)
            .as_ref()
            .map(|device| device.sync.account().clone())
            .ok_or(SyncError::NotSignedIn)
    }
}
