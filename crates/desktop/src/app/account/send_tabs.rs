//! Account inbox delivery. The event stream only nudges the worker. Message decryption,
//! acknowledgements and notification decisions stay on the receiver's account worker.

use std::{
    sync::{
        Arc, Mutex,
        atomic::{AtomicBool, Ordering},
    },
    time::{Duration, Instant, SystemTime, UNIX_EPOCH},
};

use account::{Account, events::ServerEvent, sendtab::ReceivedTab};

use serde::{Deserialize, Serialize};

use super::{State, lock, sync};

const MAX_AGE: u64 = 7 * 24 * 60 * 60 * 1000;
const MAX_ITEMS: usize = 120;
const TOAST_INTERVAL: Duration = Duration::from_secs(60);

#[derive(Clone, Serialize, Deserialize)]
pub(crate) struct InboxTab {
    pub(crate) tab: ReceivedTab,
    pub(crate) acted: bool,
}

#[derive(Default)]
pub(super) struct Mailbox {
    pub(super) tabs: Vec<InboxTab>,
    last_notification: Option<Instant>,
    toast: Option<String>,
    system_notice: Option<String>,
}

#[derive(Serialize, Deserialize)]
pub(super) struct SavedInbox {
    pub(super) device: String,
    pub(super) tabs: Vec<InboxTab>,
}

pub(super) fn load(folder: &std::path::Path, account: &Account) -> account::Result<Mailbox> {
    let file = sync::store::File::for_data(folder, account, "inbox")?;
    let mut mailbox = Mailbox::default();
    let device = account.device_id()?;
    if let Some(saved) = file
        .read::<SavedInbox>()?
        .filter(|saved| saved.device == device)
    {
        mailbox.tabs = saved.tabs;
        mailbox.replace_due(Vec::new());
    }
    Ok(mailbox)
}

pub(super) fn save(
    folder: &std::path::Path,
    account: &Account,
    tabs: Vec<InboxTab>,
) -> account::Result<()> {
    let file = sync::store::File::for_data(folder, account, "inbox")?;
    file.save(&SavedInbox {
        device: account.device_id()?,
        tabs,
    })
}

impl Mailbox {
    pub(super) fn replace_due(&mut self, received: Vec<ReceivedTab>) -> Option<ReceivedTab> {
        let cutoff = now_ms().saturating_sub(MAX_AGE);
        let mut first = None;
        let may_notify = self
            .last_notification
            .is_none_or(|last| last.elapsed() >= TOAST_INTERVAL);
        for mut tab in received {
            if tab.sent_at < cutoff
                || !sync::web_url(&tab.url)
                || self.tabs.iter().any(|item| item.tab.id == tab.id)
            {
                continue;
            }
            tab.title = sync::title(&tab.title);
            if first
                .as_ref()
                .is_none_or(|old: &ReceivedTab| old.sent_at < tab.sent_at)
            {
                first = Some(tab.clone());
            }
            self.tabs.push(InboxTab { tab, acted: false });
        }
        self.tabs.retain(|item| item.tab.sent_at >= cutoff);
        self.tabs
            .sort_by_key(|item| (std::cmp::Reverse(item.tab.sent_at), item.tab.seq));
        self.tabs.truncate(MAX_ITEMS);
        if may_notify && let Some(tab) = &first {
            self.last_notification = Some(Instant::now());
            self.toast = Some(tab.id.clone());
            self.system_notice = Some(tab.id.clone());
        }
        first.filter(|_| may_notify)
    }

    pub(super) fn notification(&mut self) -> Option<ReceivedTab> {
        let id = self.system_notice.take()?;
        self.tabs
            .iter()
            .find(|item| item.tab.id == id && !item.acted)
            .map(|item| item.tab.clone())
    }

    pub(super) fn toast(&mut self) -> Option<ReceivedTab> {
        let id = self.toast.take()?;
        self.tabs
            .iter()
            .find(|item| item.tab.id == id && !item.acted)
            .map(|item| item.tab.clone())
    }
}

pub(super) struct Watch {
    device: String,
    stop: Arc<AtomicBool>,
}

impl Watch {
    pub(super) fn start(account: Arc<Account>, state: &Arc<Mutex<State>>) -> Option<Self> {
        let device = account.device_id().ok()?;
        let stop = Arc::new(AtomicBool::new(false));
        let cancelled = stop.clone();
        let target = Arc::downgrade(state);
        let watched_device = device.clone();
        std::thread::Builder::new()
            .name("sid-account-events".into())
            .spawn(move || {
                let _ = account.watch(&cancelled, |event| {
                    let Some(target) = target.upgrade() else {
                        return;
                    };
                    let mut state = lock(&target);
                    if state
                        .account
                        .as_ref()
                        .and_then(|account| account.device_id().ok())
                        .as_deref()
                        != Some(watched_device.as_str())
                    {
                        return;
                    }
                    match event {
                        ServerEvent::Ready { .. } | ServerEvent::Resync => {
                            state.inbox_due = true;
                            if state.view.sync_error.is_none() {
                                state.next_sync = None;
                            }
                        }
                        ServerEvent::Sync { .. } if state.view.sync_error.is_none() => {
                            state.next_sync = None;
                        }
                        ServerEvent::Inbox { .. } => state.inbox_due = true,
                        ServerEvent::Join { .. } | ServerEvent::JoinUpdate { .. } => {
                            state.approvals.due = true;
                        }
                        ServerEvent::Deletion => state.deletion_due = true,
                        _ => {}
                    }
                });
            })
            .ok()?;
        Some(Self { device, stop })
    }

    pub(super) fn is_current(&self, account: &Account) -> bool {
        account.device_id().is_ok_and(|id| id == self.device)
    }
}

impl Drop for Watch {
    fn drop(&mut self) {
        self.stop.store(true, Ordering::Release);
    }
}

fn now_ms() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |time| time.as_millis() as u64)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn tab(id: &str, url: &str, sent_at: u64) -> ReceivedTab {
        ReceivedTab {
            inbox_id: id.into(),
            id: id.into(),
            seq: 0,
            url: url.into(),
            title: "Page\n title".into(),
            from_device: "other".into(),
            sent_at,
        }
    }

    #[test]
    fn inbox_sorts_newest_first_and_suppresses_expired_unsafe_and_duplicate_tabs() {
        let now = now_ms();
        let mut box_ = Mailbox::default();
        let notice = box_
            .replace_due(vec![
                tab("old", "https://sid.example", now - MAX_AGE - 1),
                tab("bad", "javascript:alert(1)", now),
                tab("a", "https://sid.example/a", now - 10),
                tab("b", "https://sid.example/b", now),
                tab("a", "https://sid.example/a", now - 10),
            ])
            .unwrap();
        assert_eq!(notice.id, "b");
        assert_eq!(notice.title, "Page title");
        assert_eq!(
            box_.tabs
                .iter()
                .map(|entry| entry.tab.id.as_str())
                .collect::<Vec<_>>(),
            ["b", "a"]
        );
        assert_eq!(box_.toast().unwrap().id, "b");
        assert!(
            box_.replace_due(vec![tab("c", "https://sid.example", now)])
                .is_none()
        );
        assert!(box_.toast().is_none());
    }
}
