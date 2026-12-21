//! A profile snapshot crosses onto the account worker. Remote writes are then applied on the
//! app thread, against the snapshot they were based on, through the ordinary profile commit.

mod bookmarks;
pub(crate) mod extension_settings;
mod extensions;
mod icons;
mod links;
mod look;
mod settings;
pub(super) mod store;
mod tabs;
mod vault;

use std::{
    collections::{BTreeMap, HashMap, HashSet},
    path::Path,
    time::{SystemTime, UNIX_EPOCH},
};

use account::{
    Account, Collection, Error, PlainRecord, SyncEngine,
    schema::{
        HistoryRecord, ReadingListRecord, RecordIds, RemoteTab, RemoteTabWindow, Schema,
        TabsRecord,
    },
};
use browser_core::{AccountPreferences, HISTORY_LIMIT, Link, Profile};
pub(crate) use profile_sync::{title, web_url};
use serde::{Deserialize, Serialize};

pub(crate) use extensions::SyncedExtension;
use store::File;

use links::{history, reading_list, visit_records};
pub(crate) use look::ProfileLook;
pub(crate) use tabs::capture_window;
use tabs::{tab_windows, tabs_record};

/// The collections a person can sync, in the order of Chrome's "Customize sync".
pub(crate) const CHOICES: &[(Collection, &str)] = &[
    (Collection::Bookmarks, "Bookmarks"),
    (Collection::Extensions, "Extensions"),
    (Collection::History, "History"),
    (Collection::Settings, "Settings"),
    (Collection::ReadingList, "Reading list"),
    (Collection::Tabs, "Open tabs"),
    (Collection::Passwords, "Passwords"),
    (Collection::Autofill, "Addresses"),
];

/// Chrome's two ways to choose: "Sync everything", which "Yes, I'm in" after a sign-in turns on,
/// and "Customize sync". Either way every collection's switch is on afterwards, as everything
/// synced until then (and a Sid that does not know `sync_everything` reads the same choice from
/// the list).
pub(crate) fn choose_everything(choices: &mut AccountPreferences, everything: bool) {
    choices.sync_everything = everything;
    choices.sync = CHOICES
        .iter()
        .map(|(collection, _)| collection.name().to_owned())
        .collect();
}

pub(crate) struct Input {
    pub(crate) device: String,
    pub(crate) profile: Profile,
    /// The profile's name, color and picture, from the profile list (none for a profile that is not in it).
    pub(crate) look: Option<ProfileLook>,
    pub(crate) windows: Vec<TabWindow>,
    /// The Chrome Web Store extensions installed in this profile.
    pub(crate) extensions: Vec<SyncedExtension>,
    /// Their `chrome.storage.sync`, as the engine read it (None for one not read yet).
    pub(crate) extension_settings: extension_settings::Areas,
}

pub(crate) struct Output {
    pub(crate) device: String,
    pub(crate) last_sync: Option<u64>,
    pub(crate) error: Option<Error>,
    base: Profile,
    base_look: Option<ProfileLook>,
    incoming: BTreeMap<Collection, Vec<PlainRecord>>,
    local_extension_ids: Vec<String>,
    /// What to write into the extensions here: the account's items of their sync areas.
    pub(crate) extension_settings: BTreeMap<String, extension_settings::Change>,
}

#[derive(Clone)]
pub(crate) struct RemoteDevice {
    pub(crate) id: String,
    pub(crate) name: String,
    pub(crate) windows: Vec<TabWindow>,
    captured_at: u64,
}

#[derive(Clone)]
pub(crate) struct TabWindow {
    pub(crate) name: String,
    pub(crate) tabs: Vec<RemoteTab>,
}

pub(crate) struct Applied {
    pub(crate) device: String,
    changes: BTreeMap<Collection, Vec<PlainRecord>>,
}

impl Output {
    pub(crate) fn other_tabs(&self) -> Vec<RemoteDevice> {
        let mut devices: Vec<_> = self
            .incoming
            .get(&Collection::Tabs)
            .into_iter()
            .flatten()
            .filter(|record| record.id != self.device)
            .filter_map(|record| {
                let tabs = TabsRecord::from_record(record).ok()?;
                Some(RemoteDevice {
                    id: record.id.clone(),
                    name: title(&tabs.device_name),
                    windows: tab_windows(tabs),
                    captured_at: record.updated_at,
                })
            })
            .collect();
        devices.sort_by_key(|device| std::cmp::Reverse(device.captured_at));
        devices
    }

    /// The synced extensions this profile has not installed: from other devices, and those
    /// brought from Chrome here.
    pub(crate) fn suggested_extensions(&self) -> Vec<SyncedExtension> {
        let records = self.incoming.get(&Collection::Extensions);
        extensions::wanted(
            records.map_or(&[][..], Vec::as_slice),
            &self.local_extension_ids,
        )
    }

    /// The profile's look as the synced settings have it, when that differs from `current`.
    pub(crate) fn look(&self, current: &ProfileLook) -> Option<ProfileLook> {
        let base = self.base_look.as_ref()?;
        if !self
            .base
            .preferences
            .account
            .syncs(Collection::Settings.name())
        {
            return None;
        }
        let records = self.incoming.get(&Collection::Settings)?;
        Some(look::merge(current, base, records)).filter(|look| look != current)
    }

    pub(crate) fn apply(&self, profile: &mut Profile) -> Applied {
        let mut changes = BTreeMap::new();
        for (&collection, records) in &self.incoming {
            if !profile.preferences.account.syncs(collection.name()) {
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

#[derive(Serialize, Deserialize)]
struct LastSuccess {
    device: String,
    seconds: u64,
}

pub(super) fn last_success(folder: &Path, account: &Account) -> account::Result<Option<u64>> {
    let file = File::for_data(folder, account, "sync-status")?;
    let device = account.device_id()?;
    Ok(file
        .read::<LastSuccess>()?
        .filter(|saved| saved.device == device)
        .map(|saved| saved.seconds))
}

pub(super) fn run(
    account: &Account,
    folder: &Path,
    input: Input,
    has_consent: impl Fn() -> bool,
) -> account::Result<Output> {
    let state = account.session_state().ok_or(Error::SignedOut)?;
    let file = File::for_account(folder, account)?;
    let mut store = file.load(&state.device_id)?;
    let vault = crate::private_data::Store::new(folder);
    let mut vault_records = BTreeMap::new();
    let ids = account.record_ids();
    let now = ms_now();
    let mut enabled: Vec<_> = CHOICES
        .iter()
        .map(|&(collection, _)| collection)
        .filter(|collection| match collection {
            Collection::Passwords => {
                crate::app::policy::current().password_manager_enabled != Some(false)
            }
            Collection::Autofill => {
                crate::app::policy::current().autofill_address_enabled != Some(false)
            }
            _ => true,
        })
        .filter(|collection| input.profile.preferences.account.syncs(collection.name()))
        .collect();
    // The icons of the bookmarks go with the bookmarks, last.
    if enabled.contains(&Collection::Bookmarks) {
        enabled.push(Collection::SiteIcons);
    }
    let mut site_icons = None;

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
            Collection::Settings => {
                let mut records = settings::capture(&input.profile, &ids);
                if let Some(look) = &input.look {
                    records.extend(look::capture(look, &ids));
                }
                records
            }
            Collection::Passwords | Collection::Autofill => {
                let observed = vault::Observed::read(&vault, collection, &ids)?;
                let records = observed.records();
                vault_records.insert(collection, observed);
                records
            }
            Collection::Extensions => {
                let mut records = extensions::capture(
                    &input.extensions,
                    &input.profile.preferences.account.pending_extensions,
                    &ids,
                );
                records.extend(extension_settings::capture(
                    &input.extension_settings,
                    &ids,
                    &store,
                ));
                records
            }
            Collection::Tabs => tabs_record(&state, &input.windows, now)
                .into_iter()
                .collect(),
            Collection::SiteIcons => {
                let (seen, records) = icons::capture(
                    folder,
                    &input.profile.bookmarks,
                    &ids,
                    store.live(collection),
                );
                site_icons = Some(seen);
                records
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
    let syncs_extensions = enabled.contains(&Collection::Extensions);
    for collection in enabled {
        if !has_consent() {
            break;
        }
        let result = engine.sync_collection(collection).and_then(|report| {
            if !report.rejected.is_empty() || report.undecryptable > 0 || report.unsupported > 0 {
                return Err(Error::Protocol("some records could not be synced".into()));
            }
            Ok(report)
        });
        // The pull may have applied records before a push failed. Preserve them and the
        // acknowledged changes without forcing the same edit to be uploaded again.
        if !has_consent() {
            file.save(engine.store())?;
            break;
        }
        let records: Vec<_> = engine.store().live(collection).cloned().collect();
        if let Some(observed) = vault_records.remove(&collection) {
            observed.apply(&vault, collection, &records, &ids)?;
            engine.store_mut().remember_applied(collection, &records);
        } else if collection == Collection::SiteIcons {
            if let Some(seen) = &site_icons {
                seen.apply(folder, &records);
            }
        } else {
            incoming.insert(collection, records);
        }
        file.save(engine.store())?;
        if let Err(reason) = result {
            // The icons are an extra, and a server from before them refuses them: that is no
            // failed sync.
            if collection == Collection::SiteIcons && !matches!(reason, Error::SignedOut) {
                eprintln!("Sid: the bookmarks' icons did not sync: {reason}");
                continue;
            }
            let stop = reason.is_transient() || matches!(reason, Error::SignedOut);
            error.get_or_insert(reason);
            if stop {
                break;
            }
        }
    }
    let extension_settings = if syncs_extensions && has_consent() {
        extension_settings::changes(&input.extension_settings, &ids, engine.store())
    } else {
        BTreeMap::new()
    };
    let last_sync = if error.is_none() && has_consent() {
        let last_sync = ms_now() / 1000;
        let file = File::for_data(folder, account, "sync-status")?;
        file.save(&LastSuccess {
            device: state.device_id.clone(),
            seconds: last_sync,
        })?;
        Some(last_sync)
    } else {
        None
    };
    Ok(Output {
        device: state.device_id.clone(),
        last_sync,
        error,
        base: input.profile,
        base_look: input.look,
        incoming,
        local_extension_ids: input
            .extensions
            .into_iter()
            .map(|extension| extension.id)
            .collect(),
        extension_settings,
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

fn ms_now() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |elapsed| {
            elapsed.as_millis().try_into().unwrap_or(u64::MAX)
        })
}

#[cfg(test)]
mod tests;
