//! A profile snapshot crosses onto the account worker. Remote writes are then applied on the
//! app thread, against the snapshot they were based on, through the ordinary profile commit.

mod bookmarks;
mod settings;
mod store;

use std::{
    collections::{BTreeMap, HashMap, HashSet},
    path::Path,
    time::{SystemTime, UNIX_EPOCH},
};

use account::{
    Account, Collection, Error, PlainRecord, SyncEngine,
    schema::{
        ExtensionRecord, HistoryRecord, ReadingListRecord, RecordIds, RemoteTab, Schema, TabsRecord,
    },
};
use browser_core::{HISTORY_LIMIT, Link, Profile};
use url::Url;

use store::File;

pub(crate) const CHOICES: &[(Collection, &str)] = &[
    (Collection::Bookmarks, "Bookmarks"),
    (Collection::History, "History"),
    (Collection::Tabs, "Open tabs"),
    (Collection::Settings, "Settings"),
    (Collection::Extensions, "Extensions"),
    (Collection::ReadingList, "Reading list"),
];

pub(crate) struct Input {
    pub(crate) profile: Profile,
    pub(crate) tabs: Vec<RemoteTab>,
    pub(crate) extension_ids: Vec<String>,
}

pub(crate) struct Output {
    pub(crate) device: String,
    pub(crate) last_sync: u64,
    pub(crate) error: Option<Error>,
    base: Profile,
    incoming: BTreeMap<Collection, Vec<PlainRecord>>,
    local_extension_ids: Vec<String>,
}

pub(crate) struct Applied {
    pub(crate) device: String,
    changes: BTreeMap<Collection, Vec<PlainRecord>>,
}

impl Output {
    pub(crate) fn other_tabs(&self) -> Vec<TabsRecord> {
        let mut devices: Vec<_> = self
            .incoming
            .get(&Collection::Tabs)
            .into_iter()
            .flatten()
            .filter(|record| record.id != self.device)
            .filter_map(|record| {
                let mut tabs = TabsRecord::from_record(record).ok()?;
                tabs.captured_at = record.updated_at;
                tabs.tabs.retain(|tab| web_url(&tab.url));
                tabs.tabs.truncate(account::schema::MAX_SHARED_TABS);
                Some(tabs)
            })
            .collect();
        devices.sort_by_key(|tabs| std::cmp::Reverse(tabs.captured_at));
        devices
    }

    pub(crate) fn suggested_extensions(&self) -> Vec<String> {
        self.incoming
            .get(&Collection::Extensions)
            .into_iter()
            .flatten()
            .filter_map(|record| ExtensionRecord::from_record(record).ok())
            .map(|extension| extension.id)
            .filter(|id| {
                account::schema::is_extension_id(id) && !self.local_extension_ids.contains(id)
            })
            .collect()
    }

    pub(crate) fn apply(&self, profile: &mut Profile) -> Applied {
        let mut changes = BTreeMap::new();
        for (&collection, records) in &self.incoming {
            if !profile.preferences.account.sync.contains(collection.name()) {
                continue;
            }
            match collection {
                Collection::Bookmarks if profile.bookmarks == self.base.bookmarks => {
                    profile.bookmarks = bookmarks::materialize(records, &profile.bookmarks);
                }
                Collection::History if profile.history == self.base.history => {
                    profile.history = history(records, profile);
                }
                Collection::ReadingList if profile.reading_list == self.base.reading_list => {
                    profile.reading_list = reading_list(records, &profile.reading_list);
                }
                Collection::Settings => {
                    settings::apply(profile, &self.base, records);
                    // The settings adapter checks each field independently. The next capture
                    // identifies fields edited while this sync ran.
                    continue;
                }
                _ => continue,
            }
            changes.insert(collection, records.clone());
        }
        Applied {
            device: self.device.clone(),
            changes,
        }
    }
}

pub(super) fn run(account: &Account, folder: &Path, input: Input) -> account::Result<Output> {
    let state = account.session_state().ok_or(Error::SignedOut)?;
    let file = File::for_account(folder, account)?;
    let mut store = file.load(&state.device_id)?;
    let ids = account.record_ids();
    let now = ms_now();
    let enabled: Vec<_> = CHOICES
        .iter()
        .map(|&(collection, _)| collection)
        .filter(|collection| {
            input
                .profile
                .preferences
                .account
                .sync
                .contains(collection.name())
        })
        .collect();

    for &collection in &enabled {
        let captured = match collection {
            Collection::Bookmarks => {
                bookmarks::capture(&input.profile.bookmarks, &ids, store.live(collection))
            }
            Collection::History => visit_records(&input.profile, &ids),
            Collection::ReadingList => input
                .profile
                .reading_list
                .iter()
                .filter(|item| web_url(&item.url))
                .filter_map(|link| {
                    ReadingListRecord {
                        url: link.url.clone(),
                        title: title(&link.title),
                        added_at: link.visited_at.unwrap_or_default().saturating_mul(1000),
                        read: false,
                    }
                    .to_record(ids.keyed(Collection::ReadingList, &link.url), 1)
                    .ok()
                })
                .collect(),
            Collection::Settings => settings::capture(&input.profile, &ids),
            Collection::Extensions => input
                .extension_ids
                .iter()
                .filter(|id| account::schema::is_extension_id(id))
                .filter_map(|id| {
                    ExtensionRecord {
                        id: id.clone(),
                        name: String::new(),
                        enabled: true,
                    }
                    .to_record(ids.keyed(Collection::Extensions, id), 1)
                    .ok()
                })
                .collect(),
            Collection::Tabs => {
                TabsRecord::of(&state.device_name, &state.platform, input.tabs.clone(), 0)
                    .to_record(&state.device_id, now)
                    .into_iter()
                    .collect()
            }
            _ => continue,
        };
        store.observe(collection, captured, now);
    }
    // Persist the offline edits before the first request so the next run can retry them.
    file.save(&store)?;
    let mut engine = SyncEngine::new(account.clone(), store);
    let mut incoming = BTreeMap::new();
    let mut error = None;
    for collection in enabled {
        let result = engine.sync_collection(collection);
        // The pull may have applied records before a push failed. Preserve them and the
        // acknowledged changes without forcing the same edit to be uploaded again.
        file.save(engine.store())?;
        incoming.insert(
            collection,
            engine.store().live(collection).cloned().collect(),
        );
        if let Err(reason) = result {
            let stop = reason.is_transient() || matches!(reason, Error::SignedOut);
            error.get_or_insert(reason);
            if stop {
                break;
            }
        }
    }
    Ok(Output {
        device: state.device_id.clone(),
        last_sync: now / 1000,
        error,
        base: input.profile,
        incoming,
        local_extension_ids: input.extension_ids,
    })
}

pub(super) fn remember(account: &Account, folder: &Path, applied: Applied) -> account::Result<()> {
    if applied.changes.is_empty() || account.device_id()? != applied.device {
        return Ok(());
    }
    let file = File::for_account(folder, account)?;
    let mut store = file.load(&applied.device)?;
    for (collection, records) in applied.changes {
        store.remember_applied(collection, &records);
    }
    file.save(&store)
}

pub(crate) fn open_tabs(tabs: &browser_core::Tabs) -> impl Iterator<Item = RemoteTab> {
    tabs.iter()
        .filter(|tab| web_url(&tab.address))
        .map(|tab| RemoteTab {
            title: title(tab.label()),
            url: tab.address.clone(),
            pinned: tab.pinned,
            last_used: None,
            group: tab.group.as_deref().map(title),
        })
}

pub(crate) fn web_url(address: &str) -> bool {
    address.len() <= 4096
        && Url::parse(address).is_ok_and(|url| {
            matches!(url.scheme(), "http" | "https")
                && url.has_host()
                && url.username().is_empty()
                && url.password().is_none()
        })
}

pub(crate) fn title(value: &str) -> String {
    value
        .chars()
        .filter(|c| !c.is_control())
        .take(512)
        .collect()
}

fn ms_now() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |elapsed| {
            elapsed.as_millis().try_into().unwrap_or(u64::MAX)
        })
}

fn excluded(profile: &Profile, address: &str) -> bool {
    browser_core::shield_host(address)
        .is_some_and(|host| profile.preferences.history_text.excludes(&host))
}

fn visit_records(profile: &Profile, ids: &RecordIds) -> Vec<PlainRecord> {
    let mut seen = HashSet::new();
    profile
        .history
        .iter()
        .filter_map(|entry| {
            if !web_url(&entry.url) || excluded(profile, &entry.url) || !seen.insert(&entry.url) {
                return None;
            }
            let last_visit = entry.visited_at.unwrap_or_default().saturating_mul(1000);
            HistoryRecord {
                url: entry.url.clone(),
                title: title(&entry.title),
                last_visit,
                visits: 1,
            }
            .to_record(
                ids.keyed(Collection::History, &entry.url),
                last_visit.max(1),
            )
            .ok()
        })
        .take(HISTORY_LIMIT)
        .collect()
}

fn history(records: &[PlainRecord], profile: &Profile) -> Vec<Link> {
    let local = &profile.history;
    let mut result = links(records, local, |record| {
        let visit = HistoryRecord::from_record(record).ok()?;
        if excluded(profile, &visit.url) {
            return None;
        }
        Some((visit.url, visit.title, visit.last_visit))
    });
    result.extend(
        local
            .iter()
            .filter(|entry| !web_url(&entry.url) || excluded(profile, &entry.url))
            .cloned(),
    );
    result.sort_by_key(|entry| std::cmp::Reverse(entry.visited_at));
    result.truncate(HISTORY_LIMIT);
    result
}

fn reading_list(records: &[PlainRecord], local: &[Link]) -> Vec<Link> {
    links(records, local, |record| {
        let item = ReadingListRecord::from_record(record).ok()?;
        Some((item.url, item.title, item.added_at))
    })
}

fn links(
    records: &[PlainRecord],
    local: &[Link],
    fields: impl Fn(&PlainRecord) -> Option<(String, String, u64)>,
) -> Vec<Link> {
    let mut records: Vec<_> = records.iter().collect();
    records.sort_by(|a, b| {
        b.updated_at
            .cmp(&a.updated_at)
            .then_with(|| a.id.cmp(&b.id))
    });
    let local: HashMap<_, _> = local.iter().map(|link| (link.url.as_str(), link)).collect();
    let mut seen = HashSet::new();
    records
        .into_iter()
        .filter_map(|record| {
            let (url, label, epoch_ms) = fields(record)?;
            if !web_url(&url) || !seen.insert(url.clone()) {
                return None;
            }
            let mut link = local
                .get(url.as_str())
                .map_or_else(|| Link::new(&label, &url), |link| (*link).clone());
            link.title = title(&label);
            link.visited_at = (epoch_ms > 0).then_some(epoch_ms / 1000);
            Some(link)
        })
        .collect()
}
