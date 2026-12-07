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
mod tests {
    use browser_core::Bookmark;

    use super::*;

    fn library_in(folder: &Path) -> MobileLibrary {
        MobileLibrary::new(folder.join("library.json").to_string_lossy().into_owned())
    }

    fn addresses(library: &MobileLibrary) -> Vec<String> {
        library
            .history(String::new(), 0, 100)
            .into_iter()
            .map(|visit| visit.address)
            .collect()
    }

    #[test]
    fn bookmarks_toggle_and_survive_a_restart() {
        let folder = tempfile::tempdir().unwrap();
        let library = library_in(folder.path());
        assert!(library.toggle_bookmark("Example".into(), "https://example.org/".into()));
        assert!(library.is_bookmarked("https://example.org/".into()));

        let reopened = library_in(folder.path());
        let bookmarks = reopened.bookmarks();
        assert_eq!(bookmarks.len(), 1);
        assert_eq!(bookmarks[0].address, "https://example.org/");
        assert!(bookmarks[0].folder.is_none());
        assert!(reopened.toggle_bookmark("Example".into(), "https://example.org/".into()));
        assert!(reopened.bookmarks().is_empty());
    }

    #[test]
    fn pages_in_folders_inside_folders_are_listed_under_the_full_folder_name() {
        let folder = tempfile::tempdir().unwrap();
        let profile = Profile {
            bookmarks: vec![
                Bookmark::Page(Link::new("Top", "https://top.example/")),
                Bookmark::Folder {
                    title: "Work".into(),
                    pages: vec![Link::new("Plan", "https://plan.example/")],
                    folders: vec![Bookmark::Folder {
                        title: "Notes".into(),
                        pages: vec![Link::new("Deep", "https://deep.example/")],
                        folders: Vec::new(),
                    }],
                },
            ],
            ..Profile::default()
        };
        profile.save(&folder.path().join("library.json")).unwrap();

        let listed: Vec<_> = library_in(folder.path())
            .bookmarks()
            .into_iter()
            .map(|page| (page.address, page.folder))
            .collect();
        assert_eq!(
            listed,
            [
                ("https://top.example/".to_owned(), None),
                ("https://plan.example/".to_owned(), Some("Work".to_owned())),
                (
                    "https://deep.example/".to_owned(),
                    Some("Work › Notes".to_owned())
                ),
            ]
        );
    }

    #[test]
    fn visits_are_newest_first_and_blank_pages_are_skipped() {
        let folder = tempfile::tempdir().unwrap();
        let library = library_in(folder.path());
        assert!(library.record_visit("First".into(), "https://a.example/".into()));
        assert!(library.record_visit("Second".into(), "https://b.example/".into()));
        assert!(!library.record_visit("New tab".into(), "about:blank".into()));
        let history = library.history(String::new(), 0, 10);
        assert_eq!(history[0].address, "https://b.example/");
        assert!(history[0].visited_at.is_some());
        assert_eq!(library.history_count(), 2);

        assert!(library.remove_visit("https://a.example/".into()));
        assert!(!library.remove_visit("https://a.example/".into()));
        assert_eq!(library.history_count(), 1);
        library.clear_history(None);
        assert!(library.history(String::new(), 0, 10).is_empty());
    }

    #[test]
    fn history_is_searched_by_every_word_and_read_a_page_at_a_time() {
        let folder = tempfile::tempdir().unwrap();
        let library = library_in(folder.path());
        library.record_visit("Rust book".into(), "https://doc.rust-lang.org/book/".into());
        library.record_visit("Korean news".into(), "https://news.example.kr/".into());
        library.record_visit("Rust forum".into(), "https://users.rust-lang.org/".into());
        let found = |query: &str| -> Vec<String> {
            library
                .history(query.into(), 0, 10)
                .into_iter()
                .map(|visit| visit.title)
                .collect()
        };
        assert_eq!(found("rust"), ["Rust forum", "Rust book"]);
        assert_eq!(found("RUST book"), ["Rust book"]);
        assert_eq!(found("rust-lang.org forum"), ["Rust forum"]);
        assert_eq!(found("news kr"), ["Korean news"]);
        assert!(found("nothing here").is_empty());
        assert_eq!(library.history(String::new(), 1, 1)[0].title, "Korean news");
        assert!(library.history(String::new(), 5, 1).is_empty());
    }

    #[test]
    fn a_visit_gets_its_title_when_the_page_sets_one_later() {
        let folder = tempfile::tempdir().unwrap();
        let library = library_in(folder.path());
        library.record_visit(String::new(), "https://late.example/".into());
        assert!(library.retitle_visit("Late title".into(), "https://late.example/".into()));
        assert!(!library.retitle_visit("Late title".into(), "https://late.example/".into()));
        assert!(!library.retitle_visit("Other".into(), "https://unknown.example/".into()));
        assert_eq!(library.history(String::new(), 0, 1)[0].title, "Late title");
    }

    #[test]
    fn history_survives_a_restart_and_a_removed_visit_stays_removed() {
        let folder = tempfile::tempdir().unwrap();
        let library = library_in(folder.path());
        for address in [
            "https://a.example/",
            "https://b.example/",
            "https://c.example/",
        ] {
            assert!(library.record_visit(address.into(), address.into()));
        }
        let lines = || {
            fs::read_to_string(folder.path().join("history.jsonl"))
                .unwrap()
                .lines()
                .count()
        };
        assert_eq!(lines(), 3, "each visit is a line of the history file");

        assert!(library.remove_visit("https://b.example/".into()));
        let expected = ["https://c.example/", "https://a.example/"];
        assert_eq!(addresses(&library), expected);
        assert_eq!(addresses(&library_in(folder.path())), expected);

        library.clear_history(None);
        assert!(addresses(&library_in(folder.path())).is_empty());
    }

    #[test]
    fn history_can_be_cleared_from_a_time_on() {
        let folder = tempfile::tempdir().unwrap();
        let library = library_in(folder.path());
        library.record_visit("Old".into(), "https://old.example/".into());
        library.edit(|profile| {
            profile.history[0].visited_at = Some(1_000);
            ((), true)
        });
        library.record_visit("New".into(), "https://new.example/".into());
        library.clear_history(Some(2_000));
        assert_eq!(addresses(&library), ["https://old.example/"]);
    }

    #[test]
    fn unreadable_library_is_kept_aside_instead_of_overwritten() {
        let folder = tempfile::tempdir().unwrap();
        let path = folder.path().join("library.json");
        fs::write(&path, "{ not json").unwrap();
        let library = library_in(folder.path());
        assert_eq!(library.history_count(), 0);
        assert!(folder.path().join("library.json.unreadable").exists());
        assert!(!path.exists());
    }

    #[test]
    fn the_reading_list_keeps_new_pages_first_and_survives_a_restart() {
        let folder = tempfile::tempdir().unwrap();
        let library = library_in(folder.path());
        assert!(library.add_to_reading_list("One".into(), "https://one.example/".into()));
        assert!(library.add_to_reading_list("Two".into(), "https://two.example/".into()));
        assert!(!library.add_to_reading_list("Two".into(), "https://two.example/".into()));
        assert!(!library.add_to_reading_list("Blank".into(), "about:blank".into()));
        assert!(!library.add_to_reading_list("Script".into(), "javascript:1".into()));
        let reopened = library_in(folder.path());
        let titles: Vec<_> = reopened
            .reading_list()
            .into_iter()
            .map(|page| page.title)
            .collect();
        assert_eq!(titles, ["Two", "One"]);
        assert!(reopened.is_in_reading_list("https://one.example/".into()));
        assert!(reopened.remove_from_reading_list("https://one.example/".into()));
        assert!(!reopened.remove_from_reading_list("https://one.example/".into()));
        reopened.clear_reading_list();
        assert!(library_in(folder.path()).reading_list().is_empty());
    }

    #[test]
    fn the_new_tab_page_lists_pins_then_bookmarks_then_visits_one_a_site() {
        let folder = tempfile::tempdir().unwrap();
        let library = library_in(folder.path());
        library.record_visit("Visited".into(), "https://visited.example/a".into());
        library.record_visit(
            "Visited again".into(),
            "https://www.visited.example/b".into(),
        );
        library.record_visit("News".into(), "https://news.example/".into());
        library.toggle_bookmark("Marked".into(), "https://marked.example/".into());
        assert!(library.add_shortcut("Pinned".into(), "https://pinned.example/".into()));
        assert!(!library.add_shortcut("Pinned".into(), "https://pinned.example/".into()));
        assert!(!library.add_shortcut("Blank".into(), "about:blank".into()));

        let titles = |limit: u32| -> Vec<String> {
            library
                .top_sites(limit)
                .into_iter()
                .map(|site| site.title)
                .collect()
        };
        assert_eq!(titles(10), ["Pinned", "Marked", "News", "Visited again"]);
        assert_eq!(titles(2), ["Pinned", "Marked"]);
        assert!(library.remove_shortcut("https://pinned.example/".into()));
        assert!(!library.remove_shortcut("https://pinned.example/".into()));
        assert_eq!(library_in(folder.path()).shortcuts().len(), 0);
    }

    #[test]
    fn a_decision_about_a_permission_is_kept_by_site_and_never_allows_a_private_tab() {
        let folder = tempfile::tempdir().unwrap();
        let library = library_in(folder.path());
        let state = |library: &MobileLibrary, address: &str, private| {
            library.permission_state(address.into(), MobilePermission::Camera, private)
        };
        assert_eq!(
            state(&library, "https://meet.example/room", false),
            MobilePermissionState::Ask
        );
        library.set_permission_state(
            "https://meet.example/room".into(),
            MobilePermission::Camera,
            MobilePermissionState::Allow,
        );
        library.set_permission_state(
            "https://other.example/".into(),
            MobilePermission::Location,
            MobilePermissionState::Block,
        );
        let reopened = library_in(folder.path());
        assert_eq!(
            state(&reopened, "https://meet.example/other", false),
            MobilePermissionState::Allow
        );
        assert_eq!(
            state(&reopened, "https://meet.example/other", true),
            MobilePermissionState::Ask
        );
        assert_eq!(
            state(&reopened, "http://meet.example/", false),
            MobilePermissionState::Ask,
            "another origin"
        );
        assert_eq!(
            reopened.permission_state(
                "https://other.example/".into(),
                MobilePermission::Location,
                true
            ),
            MobilePermissionState::Block,
            "a refusal holds in a private tab too"
        );
        assert_eq!(reopened.site_permissions().len(), 2);

        reopened.set_permission_state(
            "https://meet.example/".into(),
            MobilePermission::Camera,
            MobilePermissionState::Ask,
        );
        assert_eq!(
            state(&reopened, "https://meet.example/", false),
            MobilePermissionState::Ask
        );
        reopened.reset_site_permissions();
        assert!(reopened.site_permissions().is_empty());
        assert!(library_in(folder.path()).site_permissions().is_empty());
    }
}
