//! Answering join requests on a device that holds the account key (`sid-server/docs/federated-sign-in.md` 4.3): show
//! who asks, give a nonce and a one-time key, show the code once the asking device revealed its nonce, and grant the
//! key when the person says the codes match.

use super::*;
use crate::{
    crypto::{ApproverKeys, CodeInput, commitment_matches, match_code},
    protocol::{ApproverNonceRequest, GrantRequest, JoinList, JoinWire},
};

/// A request from a device that asks for the account key.
#[derive(Clone, Debug)]
pub struct JoinRequestEntry {
    pub id: String,
    pub device_id: String,
    pub device_name: String,
    pub platform: String,
    pub created_at: u64,
    pub expires_at: u64,
    /// Another device of the account is answering it already.
    pub taken: bool,
    public_key: [u8; 32],
    commitment: Vec<u8>,
}

/// An answer in progress: the nonce and one-time key this device gave, and the code once it can be shown.
pub struct Approval {
    pub request: JoinRequestEntry,
    keys: ApproverKeys,
    code: Option<String>,
}

impl Approval {
    pub fn code(&self) -> Option<&str> {
        self.code.as_deref()
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum ApprovalProgress {
    /// The asking device has not revealed its nonce yet.
    Waiting,
    /// Show these digits next to the question whether they match the other device's.
    Code(String),
    /// The request was answered elsewhere, withdrawn or ran out (`denied`, `granted`, `expired`).
    Closed(String),
}

fn entry(wire: JoinWire, own_device: &str) -> Result<JoinRequestEntry> {
    let device = wire
        .device
        .ok_or_else(|| Error::Protocol("a join request without its device".into()))?;
    Ok(JoinRequestEntry {
        taken: wire
            .approver
            .as_deref()
            .is_some_and(|approver| approver != own_device),
        public_key: b64_decode_fixed::<32>(&device.public_key)?,
        commitment: b64_decode(&wire.commitment)?,
        id: wire.id,
        device_id: device.id,
        device_name: device.name,
        platform: device.platform,
        created_at: wire.created_at,
        expires_at: wire.expires_at,
    })
}

impl Account {
    /// The requests waiting for an answer.
    pub fn join_requests(&self) -> Result<Vec<JoinRequestEntry>> {
        let own = self.device_id()?;
        let list: JoinList = self.authed(Method::Get, "/v1/join", None::<&()>)?;
        list.requests
            .into_iter()
            .map(|wire| entry(wire, &own))
            .collect()
    }

    /// Starts answering a request: this device gives its nonce and one-time key and becomes the one that may grant it.
    pub fn begin_approval(&self, request: JoinRequestEntry) -> Result<Approval> {
        let keys = ApproverKeys::generate();
        self.authed_empty(
            Method::Post,
            &format!("/v1/join/{}/nonce", request.id),
            Some(&ApproverNonceRequest {
                nonce: b64_encode(keys.nonce()),
                public_key: b64_encode(keys.public_key()),
            }),
        )?;
        Ok(Approval {
            request,
            keys,
            code: None,
        })
    }

    /// Waits up to `wait_secs` (at most 30) for the asking device to reveal its nonce, checks it against the
    /// commitment it made first, and gives the code to show.
    pub fn approval_code(
        &self,
        approval: &mut Approval,
        wait_secs: u64,
    ) -> Result<ApprovalProgress> {
        let path = format!(
            "/v1/join/{}?wait={}&after=1",
            approval.request.id,
            wait_secs.min(30)
        );
        let wire: JoinWire = self.authed(Method::Get, &path, None::<&()>)?;
        if wire.state != "open" {
            return Ok(ApprovalProgress::Closed(wire.state));
        }
        if let Some(code) = &approval.code {
            return Ok(ApprovalProgress::Code(code.clone()));
        }
        let Some(nonce) = &wire.requester_nonce else {
            return Ok(ApprovalProgress::Waiting);
        };
        let requester_nonce = b64_decode_fixed::<32>(nonce)?;
        let request = &approval.request;
        // The device revealed the nonce it committed to before this device gave its own; anything else means the
        // server changed something between the two.
        if !commitment_matches(&request.public_key, &requester_nonce, &request.commitment) {
            return Err(Error::Protocol(
                "the asking device's nonce does not match its commitment".into(),
            ));
        }
        let code = match_code(&CodeInput {
            account_id: &self.account_id()?,
            request_id: &request.id,
            requester_key: &request.public_key,
            approver_key: &approval.keys.public_key(),
            requester_nonce: &requester_nonce,
            approver_nonce: approval.keys.nonce(),
        });
        approval.code = Some(code.clone());
        Ok(ApprovalProgress::Code(code))
    }

    /// Hands the account key to the asking device, after the person said the codes match.
    pub fn grant_join(&self, approval: &Approval) -> Result<()> {
        if approval.code.is_none() {
            return Err(Error::Invalid(
                "grant only after both devices showed the code",
            ));
        }
        let request = &approval.request;
        let sealed = approval.keys.seal_grant(
            &request.public_key,
            &request.device_id,
            &request.id,
            self.key(),
        )?;
        let proof = device_key_proof(self.key(), &request.device_id, &request.public_key);
        self.authed_empty(
            Method::Post,
            &format!("/v1/join/{}/grant", request.id),
            Some(&GrantRequest {
                sealed: b64_encode(sealed),
                key_proof: b64_encode(proof),
            }),
        )
    }

    /// Refuses a request (the codes differ, or the person does not know the device).
    pub fn deny_join(&self, request_id: &str) -> Result<()> {
        self.authed_empty(
            Method::Post,
            &format!("/v1/join/{request_id}/deny"),
            None::<&()>,
        )
    }
}
