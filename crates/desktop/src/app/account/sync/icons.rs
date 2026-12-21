//! The icons of bookmarked sites, carried to the account's other devices beside the bookmarks
//! (`Collection::SiteIcons`), so that a bookmark shows its icon there before its site is visited.

use std::{
    collections::{BTreeMap, HashMap},
    path::Path,
};

use account::{
    Collection, PlainRecord,
    schema::{RecordIds, Schema, SiteIconRecord},
};
use base64::{Engine as _, engine::general_purpose::STANDARD};
use browser_core::Bookmark;
use serde_json::Value;

use crate::icons::{bookmark_icon_keys, keep_sent_icons, kept_icon};

/// A larger picture than this stays on its device: a page's icon is 32 px.
const LARGEST: usize = 16 * 1024;
/// The most icons sent from here: the local sync state has a size it cannot pass.
const MOST: usize = 4_000;

/// What this device had when a sync began.
pub(super) struct Icons {
    /// The PNG kept for each bookmarked page and site, by key.
    before: BTreeMap<String, Option<Vec<u8>>>,
    /// What was captured of them, by record id.
    captured: HashMap<String, Value>,
}

/// The records of the icons of `bookmarks`, from what the profile in `folder` keeps; `previous`
/// are the records of the last sync.
pub(super) fn capture<'a>(
    folder: &Path,
    bookmarks: &[Bookmark],
    ids: &RecordIds,
    previous: impl Iterator<Item = &'a PlainRecord>,
) -> (Icons, Vec<PlainRecord>) {
    let previous: HashMap<&str, &PlainRecord> = previous
        .map(|record| (record.id.as_str(), record))
        .collect();
    let mut before = BTreeMap::new();
    let mut records = Vec::new();
    for key in bookmark_icon_keys(bookmarks) {
        let png = kept_icon(folder, &key);
        let id = ids.keyed(Collection::SiteIcons, &key);
        let sent = png
            .as_deref()
            .filter(|png| png.len() <= LARGEST && records.len() < MOST);
        let record = match sent {
            Some(png) => SiteIconRecord {
                key: key.clone(),
                png: STANDARD.encode(png),
            }
            .to_record(id, 1)
            .ok(),
            // Nothing to send from here: what another device sent stays as it is, and only a
            // record left out altogether is taken for a bookmark that was removed.
            None => previous.get(id.as_str()).map(|record| (*record).clone()),
        };
        before.insert(key, png);
        records.extend(record);
    }
    let captured = records
        .iter()
        .map(|record| (record.id.clone(), record.data.clone()))
        .collect();
    (Icons { before, captured }, records)
}

impl Icons {
    /// Keeps the icons of `records`, the account's after the sync: where nothing is kept here, and
    /// where another device's icon changed while this one's stayed.
    pub(super) fn apply(&self, folder: &Path, records: &[PlainRecord]) {
        let sent: Vec<(String, Vec<u8>)> = records
            .iter()
            .filter_map(|record| {
                let icon = SiteIconRecord::from_record(record).ok()?;
                let take = match kept_icon(folder, &icon.key) {
                    None => true,
                    // An icon a page sent while the sync ran is newer than the account's.
                    Some(current) => {
                        self.before.get(&icon.key).and_then(Option::as_ref) == Some(&current)
                            && self
                                .captured
                                .get(&record.id)
                                .is_some_and(|captured| *captured != record.data)
                    }
                };
                let png = STANDARD.decode(&icon.png).ok()?;
                take.then_some((icon.key, png))
            })
            .collect();
        keep_sent_icons(folder, &sent);
    }
}

#[cfg(test)]
mod tests;
