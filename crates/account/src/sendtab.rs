//! Send-tab: a page sealed to another of the person's devices (protocol 8).

use serde::{Deserialize, Serialize};

use crate::{
    client::Account,
    crypto::{
        b64_decode, b64_decode_fixed, b64_encode, key_proof_matches, open_sealed, seal_to,
        tag_key_mac,
    },
    error::{Error, Result},
    protocol::{InboxList, InboxPost, InboxPosted},
    record::random_id,
    schema::is_web_url,
    transport::Method,
};

/// The longest address that is sent.
pub const MAX_URL: usize = 8 * 1024;
/// The longest title that is sent (longer ones are cut).
pub const MAX_TITLE: usize = 512;
/// Messages remembered to drop a replay.
const REMEMBERED: usize = 256;
/// A message older than the server keeps them (seven days) plus a day is a replay.
const MAX_AGE_MS: u64 = 8 * 24 * 3600 * 1000;
/// A message from further ahead than a day was made on a clock that is wrong.
const MAX_AHEAD_MS: u64 = 24 * 3600 * 1000;

#[derive(Serialize, Deserialize)]
struct Plain {
    v: u32,
    #[serde(rename = "type")]
    kind: String,
    id: String,
    url: String,
    title: String,
    sent_at: u64,
    from: String,
    tag: String,
}

/// A page another device sent.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct ReceivedTab {
    /// The server's id of the inbox message: pass the tab to [`Account::ack_tab`] once it is shown.
    pub inbox_id: String,
    pub seq: u64,
    /// The sender's own id of the message (the same for a replay).
    pub id: String,
    pub url: String,
    pub title: String,
    /// The sending device's id.
    pub from_device: String,
    /// When the sender sent it, Unix milliseconds on the sender's clock.
    pub sent_at: u64,
}

/// What a look into the inbox found.
#[derive(Debug, Default)]
pub struct Inbox {
    pub tabs: Vec<ReceivedTab>,
    /// Messages that did not check out (not sealed to this device, a wrong tag, not a web page) and were removed.
    pub dropped: usize,
}

fn length_prefixed(out: &mut Vec<u8>, field: &str) {
    out.extend_from_slice(&(field.len() as u32).to_be_bytes());
    out.extend_from_slice(field.as_bytes());
}

/// The tag that proves the sender holds the account key.
fn tag_of(account: &Account, plain: &Plain, recipient: &str) -> [u8; 32] {
    let mut data = b"sid-sendtab-tag-v1\0".to_vec();
    for field in [&plain.from, recipient, &plain.id, &plain.url, &plain.title] {
        length_prefixed(&mut data, field);
    }
    data.extend_from_slice(&plain.sent_at.to_be_bytes());
    tag_key_mac(account.key(), &[&data])
}

impl Account {
    /// Sends a page to one of the account's other devices. Only `http` and `https` addresses go, and only to a
    /// device whose key was registered by a holder of the account key.
    pub fn send_tab(&self, target_device_id: &str, url: &str, title: &str) -> Result<()> {
        if url.len() > MAX_URL || !is_web_url(url) {
            return Err(Error::Invalid("only web pages can be sent"));
        }
        let own = self.device_id()?;
        if own == target_device_id {
            return Err(Error::Invalid("pick another device"));
        }
        let target = self
            .devices()?
            .into_iter()
            .find(|device| device.id == target_device_id)
            .ok_or(Error::Invalid("no such device"))?;
        if !target.verified {
            return Err(Error::Invalid("the device's key is not verified"));
        }
        let mut plain = Plain {
            v: 1,
            kind: "tab".into(),
            id: random_id(),
            url: url.to_owned(),
            title: title.chars().take(MAX_TITLE).collect(),
            sent_at: self.now() * 1000,
            from: own,
            tag: String::new(),
        };
        plain.tag = b64_encode(tag_of(self, &plain, &target.id));
        let json = serde_json::to_vec(&plain).map_err(|_| Error::Invalid("message"))?;
        let sealed = seal_to(&target.public_key, &target.id, &json)?;
        let _: InboxPosted = self.authed(
            Method::Post,
            &format!("/v1/devices/{}/inbox", target.id),
            Some(&InboxPost {
                payload: &b64_encode(sealed),
            }),
        )?;
        Ok(())
    }

    /// The pages other devices sent. Messages that fail their checks are removed; valid ones stay in the inbox
    /// until [`Account::ack_tab`], and are not returned twice while this object lives.
    pub fn poll_inbox(&self) -> Result<Inbox> {
        let own = self.device_id()?;
        let mut messages = Vec::new();
        let mut after = 0;
        loop {
            let page: InboxList = self.authed(
                Method::Get,
                &format!("/v1/inbox?after={after}&limit=100"),
                None::<&()>,
            )?;
            messages.extend(page.messages);
            if !page.more {
                break;
            }
            after = page.next;
        }
        let mut inbox = Inbox::default();
        for message in messages {
            let opened = b64_decode(&message.payload)
                .and_then(|bytes| open_sealed(self.device_keys(), &own, &bytes))
                .ok()
                .and_then(|plain| serde_json::from_slice::<Plain>(&plain).ok())
                .filter(|plain| self.plain_is_good(plain, &own, &message.from));
            let Some(plain) = opened else {
                inbox.dropped += 1;
                let _ = self.authed_empty(
                    Method::Delete,
                    &format!("/v1/inbox/{}", message.id),
                    None::<&()>,
                );
                continue;
            };
            {
                let mut seen = self
                    .shared
                    .seen_tabs
                    .lock()
                    .unwrap_or_else(|poisoned| poisoned.into_inner());
                let key = format!("{}\u{0}{}", plain.id, message.id);
                if seen.iter().any(|known| *known == key) {
                    continue; // listed before and not yet acknowledged
                }
                if seen
                    .iter()
                    .any(|known| known.starts_with(&format!("{}\u{0}", plain.id)))
                {
                    drop(seen);
                    inbox.dropped += 1; // the same message put in the inbox again: a replay
                    let _ = self.authed_empty(
                        Method::Delete,
                        &format!("/v1/inbox/{}", message.id),
                        None::<&()>,
                    );
                    continue;
                }
                if seen.len() >= REMEMBERED {
                    seen.pop_front();
                }
                seen.push_back(key);
            }
            inbox.tabs.push(ReceivedTab {
                inbox_id: message.id,
                seq: message.seq,
                id: plain.id,
                url: plain.url,
                title: plain.title,
                from_device: plain.from,
                sent_at: plain.sent_at,
            });
        }
        Ok(inbox)
    }

    fn plain_is_good(&self, plain: &Plain, own: &str, from_server: &str) -> bool {
        if plain.v != 1
            || plain.kind != "tab"
            || plain.from != from_server
            || !is_web_url(&plain.url)
        {
            return false;
        }
        if plain.url.len() > MAX_URL || plain.title.chars().count() > MAX_TITLE {
            return false;
        }
        let now = self.now() * 1000;
        if plain.sent_at > now + MAX_AHEAD_MS || plain.sent_at + MAX_AGE_MS < now {
            return false;
        }
        let Ok(tag) = b64_decode_fixed::<32>(&plain.tag) else {
            return false;
        };
        let expected = tag_of(self, plain, own);
        subtle_eq(&expected, &tag)
    }

    /// Tells the server a tab was shown, so that it leaves the inbox.
    pub fn ack_tab(&self, tab: &ReceivedTab) -> Result<()> {
        self.authed_empty(
            Method::Delete,
            &format!("/v1/inbox/{}", tab.inbox_id),
            None::<&()>,
        )
    }

    /// Whether a device is a good send-tab target (its key proof checks).
    pub fn is_verified_device(&self, device_id: &str, public_key: &[u8; 32], proof: &[u8]) -> bool {
        key_proof_matches(self.key(), device_id, public_key, proof)
    }
}

fn subtle_eq(a: &[u8; 32], b: &[u8; 32]) -> bool {
    use subtle::ConstantTimeEq;
    a.ct_eq(b).into()
}
