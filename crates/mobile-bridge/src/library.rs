//! What a person keeps in the mobile apps: bookmarks, visit history, the reading list, shortcuts,
//! the choices they made and what sites may use. It is browser-core's `Profile`, so iOS and
//! Android follow the same rules as desktop, saved to one JSON file that the platform chooses
//! (visits are kept in `history.jsonl` beside it, as on desktop). Choices that only a phone has
//! are in `mobile.json` beside it.

mod bookmark_import;
mod bookmarks;
mod settings;
mod suggest;

use std::{
    collections::BTreeSet,
    fs,
    path::{Path, PathBuf},
    sync::{Mutex, MutexGuard},
};

use browser_core::{Link, Profile, ProfileFiles, SitePermission, site_origin, web_address};
use serde::{Deserialize, Serialize};

use crate::files;

#[derive(Clone, Debug, PartialEq, Eq, uniffi::Record)]
pub struct MobileVisit {
    pub title: String,
    pub address: String,
    /// Seconds since the Unix epoch, when the visit was recorded.
    pub visited_at: Option<u64>,
}

/// A page the reading list or the new tab page lists.
#[derive(Clone, Debug, PartialEq, Eq, uniffi::Record)]
pub struct MobileSite {
    pub title: String,
    pub address: String,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, uniffi::Enum)]
pub enum MobilePermission {
    Camera,
    Microphone,
    Location,
}

impl MobilePermission {
    fn core(self) -> SitePermission {
        match self {
            Self::Camera => SitePermission::Camera,
            Self::Microphone => SitePermission::Microphone,
            Self::Location => SitePermission::Location,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, uniffi::Enum)]
pub enum MobilePermissionState {
    /// Nothing was decided: the site is asked about.
    Ask,
    Allow,
    Block,
}

#[derive(Clone, Debug, PartialEq, Eq, uniffi::Record)]
pub struct MobileSitePermission {
    pub origin: String,
    pub permission: MobilePermission,
    pub state: MobilePermissionState,
}

/// Choices that only a phone has, in `mobile.json`.
#[derive(Default, Serialize, Deserialize)]
#[serde(default)]
pub(crate) struct MobilePrefs {
    /// Sites (hosts without `www.`) that are asked for as a computer's page, not a phone's.
    pub(crate) desktop_sites: BTreeSet<String>,
}

/// The profile, and what its files held at the last save, so that a visit adds a line to the
/// history file instead of writing all of history again.
pub(crate) struct State {
    pub(crate) profile: Profile,
    pub(crate) files: ProfileFiles,
    pub(crate) mobile: MobilePrefs,
}

/// Bookmarks and visit history, saved to one JSON file that the platform chooses.
#[derive(uniffi::Object)]
pub struct MobileLibrary {
    pub(crate) path: PathBuf,
    pub(crate) state: Mutex<State>,
}

impl MobileLibrary {
    pub(crate) fn state(&self) -> MutexGuard<'_, State> {
        self.state.lock().unwrap_or_else(|error| error.into_inner())
    }

    fn mobile_path(&self) -> PathBuf {
        files::sibling(&self.path, "mobile.json")
    }

    /// Changes the profile and saves it when the change says that it changed something.
    pub(crate) fn edit<R>(&self, change: impl FnOnce(&mut Profile) -> (R, bool)) -> R {
        let mut state = self.state();
        let (result, changed) = change(&mut state.profile);
        if changed {
            let State {
                profile,
                files: kept,
                ..
            } = &mut *state;
            if let Err(error) = profile.save_to(&self.path, kept) {
                eprintln!("Sid: could not save the library: {error}");
            }
        }
        result
    }

    fn edit_mobile<R>(&self, change: impl FnOnce(&mut MobilePrefs) -> (R, bool)) -> R {
        let mut state = self.state();
        let (result, changed) = change(&mut state.mobile);
        if changed && let Err(error) = files::save_json(&self.mobile_path(), &state.mobile) {
            eprintln!("Sid: could not save the settings: {error}");
        }
        result
    }
}

#[uniffi::export]
impl MobileLibrary {
    #[uniffi::constructor]
    pub fn new(path: String) -> Self {
        let path = PathBuf::from(path);
        let profile = match Profile::load(&path) {
            Ok(Some(profile)) => profile,
            Ok(None) => first_profile(),
            Err(error) => {
                eprintln!("Sid: could not read the library, starting empty: {error}");
                keep_unreadable_copy(&path);
                first_profile()
            }
        };
        let mobile = files::load_json(&files::sibling(&path, "mobile.json"));
        Self {
            path,
            state: Mutex::new(State {
                profile,
                files: ProfileFiles::default(),
                mobile,
            }),
        }
    }

    /// The number of visits remembered.
    pub fn history_count(&self) -> u32 {
        u32::try_from(self.state().profile.history.len()).unwrap_or(u32::MAX)
    }

    /// Visits, newest first, whose title or address has every word of `query` (all of them when
    /// it is empty), `limit` of them from the `offset`th.
    pub fn history(&self, query: String, offset: u32, limit: u32) -> Vec<MobileVisit> {
        let words = words_of(&query);
        self.state()
            .profile
            .history
            .iter()
            .filter(|visit| matches_words(&words, &visit.title, &visit.url))
            .skip(usize::try_from(offset).unwrap_or(usize::MAX))
            .take(usize::try_from(limit).unwrap_or(usize::MAX))
            .map(|visit| MobileVisit {
                title: visit.title.clone(),
                address: visit.url.clone(),
                visited_at: visit.visited_at,
            })
            .collect()
    }

    /// Records a finished page load. Blank and internal pages are ignored. A private tab must
    /// never call this.
    pub fn record_visit(&self, title: String, address: String) -> bool {
        self.edit(|profile| {
            let changed = profile.record_visit(&title, &address);
            (changed, changed)
        })
    }

    /// Gives a visit's page its title, once the page has one (a visit is recorded when a load
    /// finishes, and some pages set their title later).
    pub fn retitle_visit(&self, title: String, address: String) -> bool {
        self.edit(|profile| {
            let changed = profile
                .history
                .iter_mut()
                .find(|visit| visit.url == address && visit.title != title)
                .map(|visit| visit.title = title)
                .is_some();
            (changed, changed)
        })
    }

    /// Removes every visit to the address. Returns whether anything changed.
    pub fn remove_visit(&self, address: String) -> bool {
        self.edit(|profile| {
            let before = profile.history.len();
            profile.history.retain(|visit| visit.url != address);
            let changed = profile.history.len() != before;
            (changed, changed)
        })
    }

    /// Forgets the visits made since a time (seconds since the Unix epoch), or all of them.
    pub fn clear_history(&self, since: Option<u64>) {
        self.edit(|profile| {
            let before = profile.history.len();
            profile.clear_history(since);
            ((), profile.history.len() != before)
        });
    }

    /// The reading list, newest first.
    pub fn reading_list(&self) -> Vec<MobileSite> {
        self.state().profile.reading_list.iter().map(site).collect()
    }

    pub fn is_in_reading_list(&self, address: String) -> bool {
        self.state()
            .profile
            .reading_list
            .iter()
            .any(|page| page.url == address)
    }

    /// Adds a page to the reading list. False when it is no web page or is there already.
    pub fn add_to_reading_list(&self, title: String, address: String) -> bool {
        self.edit(|profile| {
            let changed = profile.save_to_reading_list(&title, &address);
            (changed, changed)
        })
    }

    pub fn remove_from_reading_list(&self, address: String) -> bool {
        self.edit(|profile| {
            let before = profile.reading_list.len();
            profile.remove_from_reading_list(&address);
            let changed = profile.reading_list.len() != before;
            (changed, changed)
        })
    }

    pub fn clear_reading_list(&self) {
        self.edit(|profile| {
            let changed = !profile.reading_list.is_empty();
            profile.reading_list.clear();
            ((), changed)
        });
    }

    /// Pages pinned to the new tab page.
    pub fn shortcuts(&self) -> Vec<MobileSite> {
        self.state().profile.shortcuts.iter().map(site).collect()
    }

    /// Pins a page to the new tab page. False when it is no web page or is pinned already.
    pub fn add_shortcut(&self, title: String, address: String) -> bool {
        self.edit(|profile| {
            let Some(address) =
                web_address(&address).filter(|address| address != browser_core::NEW_TAB)
            else {
                return (false, false);
            };
            if profile.shortcuts.iter().any(|page| page.url == address) {
                return (false, false);
            }
            profile.shortcuts.push(Link::new(title, address));
            (true, true)
        })
    }

    pub fn remove_shortcut(&self, address: String) -> bool {
        self.edit(|profile| {
            let before = profile.shortcuts.len();
            profile.shortcuts.retain(|page| page.url != address);
            let changed = profile.shortcuts.len() != before;
            (changed, changed)
        })
    }

    /// The tiles of the new tab page, at most `limit`: the pinned pages, then bookmarks, then
    /// the latest visits, one a site.
    pub fn top_sites(&self, limit: u32) -> Vec<MobileSite> {
        let state = self.state();
        let profile = &state.profile;
        let mut hosts = BTreeSet::new();
        let pinned = profile.shortcuts.iter().cloned();
        let bookmarked = profile
            .bookmarks
            .iter()
            .flat_map(browser_core::bookmark_tree::all_pages);
        let visited = profile.history.iter().cloned();
        pinned
            .chain(bookmarked)
            .chain(visited)
            .filter(|page| web_address(&page.url).is_some_and(|url| url != browser_core::NEW_TAB))
            .filter(|page| hosts.insert(crate::omnibox::display_host(page.url.clone())))
            .take(usize::try_from(limit).unwrap_or(usize::MAX))
            .map(|page| MobileSite {
                title: page.title,
                address: page.url,
            })
            .collect()
    }

    /// Whether a site may use the camera, the microphone or the location. A private tab never
    /// takes a decision made earlier to be an allowance.
    pub fn permission_state(
        &self,
        address: String,
        permission: MobilePermission,
        private: bool,
    ) -> MobilePermissionState {
        let Some(origin) = site_origin(&address) else {
            return MobilePermissionState::Ask;
        };
        let state = self.state();
        match state
            .profile
            .site_preferences
            .rules
            .get(&origin)
            .and_then(|rule| rule.permissions.get(&permission.core()))
        {
            Some(true) if !private => MobilePermissionState::Allow,
            Some(false) => MobilePermissionState::Block,
            _ => MobilePermissionState::Ask,
        }
    }

    /// Remembers what a person decided for a site, or forgets it with `Ask`.
    pub fn set_permission_state(
        &self,
        address: String,
        permission: MobilePermission,
        state: MobilePermissionState,
    ) {
        let Some(origin) = site_origin(&address) else {
            return;
        };
        self.edit(|profile| {
            let rules = &mut profile.site_preferences.rules;
            let before = rules
                .get(&origin)
                .and_then(|rule| rule.permissions.get(&permission.core()))
                .copied();
            let after = match state {
                MobilePermissionState::Ask => None,
                MobilePermissionState::Allow => Some(true),
                MobilePermissionState::Block => Some(false),
            };
            if before == after {
                return ((), false);
            }
            match after {
                Some(allowed) => {
                    rules
                        .entry(origin)
                        .or_default()
                        .permissions
                        .insert(permission.core(), allowed);
                }
                None => {
                    if let Some(rule) = rules.get_mut(&origin) {
                        rule.permissions.remove(&permission.core());
                    }
                }
            }
            ((), true)
        });
    }

    /// Every decision about the camera, the microphone and the location, by site.
    pub fn site_permissions(&self) -> Vec<MobileSitePermission> {
        let state = self.state();
        let mut decisions = Vec::new();
        for (origin, rule) in &state.profile.site_preferences.rules {
            for (permission, allowed) in &rule.permissions {
                let permission = match permission {
                    SitePermission::Camera => MobilePermission::Camera,
                    SitePermission::Microphone => MobilePermission::Microphone,
                    SitePermission::Location => MobilePermission::Location,
                    _ => continue,
                };
                decisions.push(MobileSitePermission {
                    origin: origin.clone(),
                    permission,
                    state: if *allowed {
                        MobilePermissionState::Allow
                    } else {
                        MobilePermissionState::Block
                    },
                });
            }
        }
        decisions
    }

    /// Forgets every decision about the camera, the microphone and the location.
    pub fn reset_site_permissions(&self) {
        self.edit(|profile| {
            let mut changed = false;
            for rule in profile.site_preferences.rules.values_mut() {
                for permission in [
                    SitePermission::Camera,
                    SitePermission::Microphone,
                    SitePermission::Location,
                ] {
                    changed |= rule.permissions.remove(&permission).is_some();
                }
            }
            ((), changed)
        });
    }
}

/// A profile for a first run: what browser-core starts with, except HTTPS-first, which a phone
/// asks for from the start (a page that does not answer over HTTPS is offered over HTTP).
fn first_profile() -> Profile {
    let mut profile = Profile::default();
    profile.preferences.web.https_only = true;
    profile
}

fn site(page: &Link) -> MobileSite {
    MobileSite {
        title: page.title.clone(),
        address: page.url.clone(),
    }
}

/// The words of a search, in lower case.
pub(crate) fn words_of(query: &str) -> Vec<String> {
    query.split_whitespace().map(str::to_lowercase).collect()
}

/// Whether every word is in the title or the address.
pub(crate) fn matches_words(words: &[String], title: &str, address: &str) -> bool {
    if words.is_empty() {
        return true;
    }
    let title = title.to_lowercase();
    let address = address.to_lowercase();
    words
        .iter()
        .all(|word| title.contains(word.as_str()) || address.contains(word.as_str()))
}

/// Moves an unreadable library aside, so the next save cannot overwrite the user's data.
fn keep_unreadable_copy(path: &Path) {
    if !path.exists() {
        return;
    }
    let copy = path.with_extension("json.unreadable");
    if let Err(error) = fs::rename(path, &copy) {
        eprintln!("Sid: could not keep the unreadable library: {error}");
    }
}

#[cfg(test)]
mod tests;
