//! Another device asks this one for the account key (`sid-server/docs/federated-sign-in.md` 4.3). The worker keeps the
//! open requests, starts an answer when the person opens one (its nonce and one-time key), waits on a thread for the
//! code, and grants or refuses. The windows show the prompts: one window per request, through `take_join_prompt` and
//! `take_code_prompt`. Granting needs the person's Touch ID, so only a window can ask for it.

use std::collections::HashSet;

use account::{Approval, ApprovalProgress, JoinRequestEntry};

use super::*;

/// A request as the interface shows it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct JoinView {
    pub(crate) id: String,
    pub(crate) name: String,
    pub(crate) platform: String,
    pub(crate) created_at: u64,
    /// Another device of the account is answering it.
    pub(crate) taken: bool,
}

/// The answer this device is giving: the code, once the asking device revealed its nonce.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct ApprovalView {
    pub(crate) id: String,
    pub(crate) name: String,
    pub(crate) platform: String,
    pub(crate) code: Option<String>,
}

#[derive(Default)]
pub(super) struct Approvals {
    entries: HashMap<String, JoinRequestEntry>,
    /// Answers whose code is shown, by request id: the nonce and one-time key this device gave.
    answers: HashMap<String, Approval>,
    prompted: HashSet<String>,
    noticed: HashSet<String>,
    code_prompted: HashSet<String>,
    /// An event said the requests changed.
    pub(super) due: bool,
}

fn view_of(entry: &JoinRequestEntry) -> JoinView {
    JoinView {
        id: entry.id.clone(),
        name: entry.device_name.clone(),
        platform: entry.platform.clone(),
        created_at: entry.created_at,
        taken: entry.taken,
    }
}

impl Worker {
    pub(super) fn refresh_joins(&self) -> Result<(), Error> {
        let entries = self.account()?.join_requests()?;
        let mut state = lock(&self.state);
        state.view.join_requests = entries.iter().map(view_of).collect();
        let open: HashSet<String> = entries.iter().map(|entry| entry.id.clone()).collect();
        let approvals = &mut state.approvals;
        approvals.answers.retain(|id, _| open.contains(id));
        approvals.prompted.retain(|id| open.contains(id));
        approvals.noticed.retain(|id| open.contains(id));
        approvals.code_prompted.retain(|id| open.contains(id));
        approvals.entries = entries
            .into_iter()
            .map(|entry| (entry.id.clone(), entry))
            .collect();
        if state
            .view
            .approval
            .as_ref()
            .is_some_and(|approval| !open.contains(&approval.id))
        {
            state.view.approval = None;
        }
        state.view.revision = state.view.revision.wrapping_add(1);
        Ok(())
    }

    /// Starts answering a request: this device gives its nonce and one-time key, then a thread waits for the code.
    pub(super) fn open_join(&self, id: &str) -> Result<(), Error> {
        let account = self.account()?;
        if lock(&self.state).approvals.answers.contains_key(id) {
            // Its code is shown already: show it again.
            lock(&self.state).approvals.code_prompted.remove(id);
            return Ok(());
        }
        let entry = lock(&self.state)
            .approvals
            .entries
            .get(id)
            .cloned()
            .ok_or(Error::Invalid("the request is no longer open"))?;
        let view = ApprovalView {
            id: entry.id.clone(),
            name: entry.device_name.clone(),
            platform: entry.platform.clone(),
            code: None,
        };
        let mut approval = account.begin_approval(entry)?;
        {
            let mut state = lock(&self.state);
            state.view.approval = Some(view);
            state.view.revision = state.view.revision.wrapping_add(1);
        }
        let sender = self.sender.clone();
        std::thread::Builder::new()
            .name("sid-account-approval".into())
            .spawn(move || {
                let mut failures = 0;
                // The request lives ten minutes; the asking device reveals its nonce within seconds of this one's.
                for _ in 0..40 {
                    match account.approval_code(&mut approval, 20) {
                        Ok(ApprovalProgress::Code(code)) => {
                            let _ = sender.send(Message::ApprovalCode(Box::new(approval), code));
                            return;
                        }
                        Ok(ApprovalProgress::Waiting) => failures = 0,
                        Ok(ApprovalProgress::Closed(_)) => break,
                        Err(error) if error.kind() == account::ErrorKind::Protocol => break,
                        Err(_) if failures < 5 => {
                            failures += 1;
                            std::thread::sleep(Duration::from_secs(2));
                        }
                        Err(_) => break,
                    }
                }
                let _ = sender.send(Message::ApprovalClosed(approval.request.id.clone()));
            })
            .map(|_| ())
            .map_err(|_| Error::Invalid("could not wait for the code"))
    }

    pub(super) fn approval_code(&self, approval: Approval, code: String) {
        let mut state = lock(&self.state);
        let id = approval.request.id.clone();
        if let Some(view) = state.view.approval.as_mut().filter(|view| view.id == id) {
            view.code = Some(code);
        }
        state.approvals.answers.insert(id, approval);
        state.view.revision = state.view.revision.wrapping_add(1);
    }

    pub(super) fn approval_closed(&self, id: &str) {
        let mut state = lock(&self.state);
        state.approvals.answers.remove(id);
        if state
            .view
            .approval
            .as_ref()
            .is_some_and(|view| view.id == id)
        {
            state.view.approval = None;
        }
        state.approvals.due = true;
        state.view.revision = state.view.revision.wrapping_add(1);
    }

    pub(super) fn grant_join(&self, id: &str) -> Result<(), Error> {
        let account = self.account()?;
        let approval = lock(&self.state)
            .approvals
            .answers
            .remove(id)
            .ok_or(Error::Invalid(
                "open the request and compare the codes first",
            ))?;
        let granted = account.grant_join(&approval);
        self.approval_closed(id);
        granted?;
        self.refresh_devices()?;
        self.refresh_joins()
    }

    pub(super) fn deny_join(&self, id: &str) -> Result<(), Error> {
        let account = self.account()?;
        let denied = account.deny_join(id);
        self.approval_closed(id);
        denied?;
        self.refresh_joins()
    }
}

impl AccountService {
    /// The next request no window has shown yet: the window that takes it shows the prompt.
    pub(crate) fn take_join_prompt(&self) -> Option<JoinView> {
        let mut state = lock(&self.0.state);
        let next = state
            .view
            .join_requests
            .iter()
            .find(|request| !request.taken && !state.approvals.prompted.contains(&request.id))
            .cloned()?;
        state.approvals.prompted.insert(next.id.clone());
        Some(next)
    }

    /// The next request the system has not told of yet, while Sid is in the background.
    pub(crate) fn take_join_notice(&self) -> Option<JoinView> {
        let mut state = lock(&self.0.state);
        let next = state
            .view
            .join_requests
            .iter()
            .find(|request| {
                !request.taken
                    && !state.approvals.noticed.contains(&request.id)
                    && !state.approvals.prompted.contains(&request.id)
            })
            .cloned()?;
        state.approvals.noticed.insert(next.id.clone());
        Some(next)
    }

    /// The code of this device's answer, once, for the window to ask whether it matches.
    pub(crate) fn take_code_prompt(&self) -> Option<ApprovalView> {
        let mut state = lock(&self.0.state);
        let approval = state
            .view
            .approval
            .clone()
            .filter(|approval| approval.code.is_some())?;
        state
            .approvals
            .code_prompted
            .insert(approval.id.clone())
            .then_some(approval)
    }
}
