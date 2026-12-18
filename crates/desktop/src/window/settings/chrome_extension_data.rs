//! What the extensions brought from Chrome keep in `chrome.storage` (an authenticator's accounts,
//! a tab saver's lists), put into their copies here: Chrome Sync would carry the sync area to a
//! new computer, and Chrome on this computer has both areas. An extension that is not installed
//! here yet keeps its data waiting, in memory only, until it is; the first time all of Chrome's
//! items go in, and later ("Sync now" again) only the keys the extension here does not have, so
//! that what it changed here stays.

use std::{collections::BTreeMap, sync::Mutex};

use engine_cef::ExtensionStorageArea;

use crate::{app::account::chrome::ExtensionData, window::BrowserWindow};

/// Chrome's data of brought extensions not put in yet, by profile and extension id. Kept in memory
/// only: an area can hold secrets (an authenticator's), and Chrome still has it if Sid quits.
static WAITING: Mutex<BTreeMap<u64, BTreeMap<String, ExtensionData>>> = Mutex::new(BTreeMap::new());

fn waiting() -> std::sync::MutexGuard<'static, BTreeMap<u64, BTreeMap<String, ExtensionData>>> {
    WAITING
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner)
}

impl BrowserWindow {
    /// Keeps Chrome's data of the brought extensions until each is installed here, and puts in
    /// at once the data of those that are. Returns how many extensions' data went in now.
    pub(in crate::window) fn bring_chrome_extension_data(
        &mut self,
        data: BTreeMap<String, ExtensionData>,
    ) -> usize {
        let Some(profile) = self.profile_id else {
            return 0;
        };
        let data: BTreeMap<String, ExtensionData> = data
            .into_iter()
            .filter(|(_, data)| !data.is_empty())
            .collect();
        if !data.is_empty() {
            waiting().entry(profile).or_default().extend(data);
        }
        self.put_chrome_extension_data()
    }

    /// An extension was just installed: when it was brought from Chrome, its Chrome data goes in,
    /// and the window says so.
    pub(in crate::window) fn chrome_data_after_install(&mut self) {
        let brought = self.put_chrome_extension_data();
        if brought > 0 {
            self.internal_pages.status(
                crate::locale::phrase(
                    "The data of {} extensions came along from Chrome.",
                    &[&brought],
                ),
                false,
            );
        }
    }

    /// Puts the waiting data of each extension that is installed here into its storage. Returns
    /// how many extensions' data went in.
    pub(in crate::window) fn put_chrome_extension_data(&mut self) -> usize {
        let Some(profile) = self.profile_id else {
            return 0;
        };
        if self.kind.is_private() || !self.engine.reaches_extension_storage() {
            return 0;
        }
        let installed: Vec<String> = self
            .extension_bar
            .all()
            .iter()
            .map(|extension| extension.id.clone())
            .collect();
        let ready: Vec<(String, ExtensionData)> = {
            let mut waiting = waiting();
            let Some(profile_data) = waiting.get_mut(&profile) else {
                return 0;
            };
            let ids: Vec<String> = profile_data
                .keys()
                .filter(|id| installed.contains(id))
                .cloned()
                .collect();
            ids.into_iter()
                .filter_map(|id| profile_data.remove(&id).map(|data| (id, data)))
                .collect()
        };
        let mut put = 0;
        for (id, data) in ready {
            let first = !self
                .profile
                .preferences
                .account
                .brought_extension_data
                .contains(&id);
            let mut started = false;
            for (area, items) in [
                (ExtensionStorageArea::Sync, data.sync.clone()),
                (ExtensionStorageArea::Local, data.local.clone()),
            ] {
                if items.is_empty() {
                    continue;
                }
                let label = format!("{id} {area:?}");
                started |= self.engine.bring_into_extension_storage(
                    &id,
                    area,
                    items,
                    first,
                    move |written| {
                        engine_cef::diagnostic(
                            "extensions",
                            &format!("Chrome's data of {label}: {written:?} items written"),
                        );
                    },
                );
            }
            if started {
                self.profile
                    .preferences
                    .account
                    .brought_extension_data
                    .insert(id);
                put += 1;
            } else {
                // The engine could not start (no page open yet): it waits for the next try.
                waiting().entry(profile).or_default().insert(id, data);
            }
        }
        if put > 0 {
            self.save_profile();
        }
        put
    }
}
