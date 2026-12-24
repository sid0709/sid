//! The icons of bookmarked sites, carried to the account's other devices beside the bookmarks
//! (`Collection::SiteIcons`), so that a bookmark shows its icon there before its site is visited.
//!
//! Their sync state is a file of its own: a Sid from before them cannot read a state that names
//! them and would start its whole sync over, and they cannot fill the one the rest syncs from.

use std::{
    collections::{BTreeMap, HashMap},
    path::Path,
};

use account::{
    Account, Collection, PlainRecord, SyncEngine,
    schema::{RecordIds, Schema, SiteIconRecord},
};
use base64::{Engine as _, engine::general_purpose::STANDARD};
use browser_core::Bookmark;

use super::store::{File, Store};
use crate::icons::{bookmark_icon_keys, keep_sent_icons, kept_icon};

const ICONS: Collection = Collection::SiteIcons;
/// A larger picture than this stays on its device: a page's icon is 32 px.
const LARGEST: usize = 16 * 1024;
/// The most icons sent from here: a local sync state has a size it cannot pass.
const MOST: usize = 4_000;

/// Syncs the icons of `bookmarks`, the account's, from and into what the profile in `folder` keeps.
pub(super) fn sync(
    account: &Account,
    folder: &Path,
    bookmarks: &[Bookmark],
    now: u64,
) -> account::Result<bool> {
    let file = File::for_data(folder, account, "icons")?;
    let mut store = file.load(&account.device_id()?)?;
    let ids = account.record_ids();
    let before = Before::capture(folder, bookmarks, &ids, &mut store, now);
    // Kept before the first request, so that the next run can send them again.
    file.save(&store)?;
    let mut engine = SyncEngine::new(account.clone(), store);
    let result = engine.sync_collection(ICONS);
    // What the pull brought stays, also when the push after it failed.
    let came = before.apply(folder, engine.store_mut());
    file.save(engine.store())?;
    result.map(|_| came)
}

/// The kept icons of the bookmarks as a sync found them, by key.
struct Before(BTreeMap<String, Option<Vec<u8>>>);

impl Before {
    /// Records in `store` what the profile in `folder` keeps of the icons of `bookmarks`.
    fn capture(
        folder: &Path,
        bookmarks: &[Bookmark],
        ids: &RecordIds,
        store: &mut Store,
        now: u64,
    ) -> Self {
        let held: HashMap<&str, &PlainRecord> = store
            .live(ICONS)
            .map(|record| (record.id.as_str(), record))
            .collect();
        let mut files = BTreeMap::new();
        let mut records = Vec::new();
        for key in bookmark_icon_keys(bookmarks) {
            let png = kept_icon(folder, &key);
            let id = ids.keyed(ICONS, &key);
            let account = held.get(id.as_str()).copied();
            // An icon the account had before the bookmark reached this device is taken as it is.
            let first = account.is_some() && !store.observed(ICONS, &id);
            let own = png
                .as_deref()
                .filter(|png| png.len() <= LARGEST && records.len() < MOST);
            let record = match own {
                Some(png) if !first => SiteIconRecord::new(key.clone(), STANDARD.encode(png))
                    .to_record(id, 1)
                    .ok(),
                // Nothing to send from here: the account's stays as it is. Only a record left out
                // altogether is taken for a bookmark that was removed.
                _ => account.cloned(),
            };
            files.insert(key, png);
            records.extend(record);
        }
        store.observe(ICONS, records, now);
        Self(files)
    }

    /// Writes the account's icons into the profile in `folder`, but not over one a page sent while
    /// the sync ran, and notes which of the bookmarks' records this device now has. Whether any
    /// was written.
    fn apply(&self, folder: &Path, store: &mut Store) -> bool {
        let mut icons = Vec::new();
        let mut here = Vec::new();
        for record in store.live(ICONS) {
            let Ok(icon) = SiteIconRecord::from_record(record) else {
                continue;
            };
            if self.0.contains_key(&icon.key) {
                here.push(record.clone());
            }
            let Ok(png) = STANDARD.decode(&icon.png) else {
                continue;
            };
            let current = kept_icon(folder, &icon.key);
            let newer_here = current.is_some() && self.0.get(&icon.key) != Some(&current);
            if !newer_here && current.as_ref() != Some(&png) {
                icons.push((icon.key, png));
            }
        }
        keep_sent_icons(folder, &icons);
        store.remember_applied(ICONS, &here);
        !icons.is_empty()
    }
}

#[cfg(test)]
mod tests;
