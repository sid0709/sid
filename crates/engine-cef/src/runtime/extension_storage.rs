//! What a window asks of Sid's own build of CEF about extensions' `chrome.storage`
//! (`crate::sid_engine::storage`): to read an area, write into it, and learn which extensions
//! changed their sync area. On stock CEF it is not available and every answer says so.

use super::Engine;
use crate::sid_engine::storage::{self, Items, StorageArea};

impl Engine {
    /// Whether this window's engine reaches extensions' storage: Sid's own build of CEF (revision
    /// 3), in a regular window with a page open.
    pub fn reaches_extension_storage(&self) -> bool {
        !self.guest && storage::available() && self.any_page_browser_id().is_some()
    }

    /// Reads the `area` of extension `id` in this window's profile. False when it cannot (then
    /// `done` is never called); otherwise `done` gets the items, or None when the read failed.
    pub fn read_extension_storage(
        &self,
        id: &str,
        area: StorageArea,
        done: impl FnOnce(Option<Items>) + 'static,
    ) -> bool {
        if self.guest {
            return false;
        }
        self.any_page_browser_id()
            .is_some_and(|browser| storage::read(browser, id, area, done))
    }

    /// Sets `set` and then removes `remove` in the `area` of extension `id`. False when it cannot
    /// (then `done` is never called); otherwise `done` says whether the write went through.
    pub fn write_extension_storage(
        &self,
        id: &str,
        area: StorageArea,
        set: &Items,
        remove: &[String],
        done: impl FnOnce(bool) + 'static,
    ) -> bool {
        if self.guest {
            return false;
        }
        self.any_page_browser_id()
            .is_some_and(|browser| storage::write(browser, id, area, set, remove, done))
    }

    /// Puts `items` into the `area` of extension `id`: all of them when `replace`, otherwise only
    /// the keys the area does not have yet, so that what the extension changed here stays. False
    /// when it cannot start (then `done` is never called); otherwise `done` gets how many items
    /// were written, or None when the read or the write failed.
    pub fn bring_into_extension_storage(
        &self,
        id: &str,
        area: StorageArea,
        items: Items,
        replace: bool,
        done: impl FnOnce(Option<usize>) + 'static,
    ) -> bool {
        if self.guest || items.is_empty() {
            return false;
        }
        let Some(browser) = self.any_page_browser_id() else {
            return false;
        };
        if replace {
            let count = items.len();
            return storage::write(browser, id, area, &items, &[], move |written| {
                done(written.then_some(count));
            });
        }
        let extension = id.to_owned();
        storage::read(browser, id, area, move |current| {
            let Some(current) = current else {
                done(None);
                return;
            };
            let missing = storage::missing_from(&current, items);
            if missing.is_empty() {
                done(Some(0));
                return;
            }
            let count = missing.len();
            let started =
                storage::write(browser, &extension, area, &missing, &[], move |written| {
                    done(written.then_some(count));
                });
            // A write that cannot start (the page went away) leaves `done` with the engine: it is
            // dropped unanswered, which the caller treats as nothing written.
            let _ = started;
        })
    }

    /// The extensions whose sync area changed in this window's profile since the last call for it.
    pub fn changed_extension_storage(&self) -> Option<Vec<String>> {
        if self.guest {
            return None;
        }
        storage::changed(self.any_page_browser_id()?)
    }

    /// A number that goes up with every change of any extension's sync area; 0 on stock CEF.
    pub fn extension_storage_serial() -> i32 {
        storage::serial()
    }

    /// The page in front, or any open page: the one the engine finds the profile through.
    fn any_page_browser_id(&self) -> Option<i32> {
        self.active
            .and_then(|tab| self.pages.get(&tab))
            .filter(|page| !page.is_closed())
            .or_else(|| self.pages.values().find(|page| !page.is_closed()))
            .map(|page| page.browser_id())
    }
}
