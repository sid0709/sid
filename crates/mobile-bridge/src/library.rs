//! Bookmarks and visit history for the mobile apps. The shared profile model in browser-core
//! already defines how bookmarks toggle and visits are recorded, so iOS and Android follow the
//! same rules as desktop. The platform chooses where the library file lives.

use std::{
    fs,
    path::{Path, PathBuf},
    sync::{Mutex, MutexGuard},
};

use browser_core::{Bookmark, Link, Profile};

#[derive(uniffi::Record)]
pub struct MobileBookmark {
    pub title: String,
    pub address: String,
    /// The folder the page is saved in, or `None` for a page at the top level.
    pub folder: Option<String>,
}

#[derive(uniffi::Record)]
pub struct MobileVisit {
    pub title: String,
    pub address: String,
    /// Seconds since the Unix epoch, when the visit was recorded.
    pub visited_at: Option<u64>,
}

/// Bookmarks and visit history, saved to one JSON file that the platform chooses.
#[derive(uniffi::Object)]
pub struct MobileLibrary {
    path: PathBuf,
    profile: Mutex<Profile>,
}

impl MobileLibrary {
    fn profile(&self) -> MutexGuard<'_, Profile> {
        self.profile
            .lock()
            .unwrap_or_else(|error| error.into_inner())
    }

    fn save(&self, profile: &Profile) {
        if let Err(error) = profile.save(&self.path) {
            eprintln!("Sid: could not save the library: {error}");
        }
    }
}

#[uniffi::export]
impl MobileLibrary {
    #[uniffi::constructor]
    pub fn new(path: String) -> Self {
        let path = PathBuf::from(path);
        let profile = match Profile::load(&path) {
            Ok(profile) => profile.unwrap_or_default(),
            Err(error) => {
                eprintln!("Sid: could not read the library, starting empty: {error}");
                keep_unreadable_copy(&path);
                Profile::default()
            }
        };
        Self {
            path,
            profile: Mutex::new(profile),
        }
    }

    pub fn bookmarks(&self) -> Vec<MobileBookmark> {
        let profile = self.profile();
        let mut bookmarks = Vec::new();
        for entry in &profile.bookmarks {
            match entry {
                Bookmark::Page(page) => bookmarks.push(bookmark(page, None)),
                Bookmark::Folder { title, pages } => {
                    bookmarks.extend(pages.iter().map(|page| bookmark(page, Some(title.clone()))))
                }
            }
        }
        bookmarks
    }

    pub fn is_bookmarked(&self, address: String) -> bool {
        self.profile().is_bookmarked(&address)
    }

    /// Saves the page, or removes it when it is already bookmarked. Returns whether anything changed.
    pub fn toggle_bookmark(&self, title: String, address: String) -> bool {
        let mut profile = self.profile();
        let changed = profile.toggle_bookmark(&title, &address);
        if changed {
            self.save(&profile);
        }
        changed
    }

    /// Visits, newest first.
    pub fn history(&self) -> Vec<MobileVisit> {
        self.profile()
            .history
            .iter()
            .map(|visit| MobileVisit {
                title: visit.title.clone(),
                address: visit.url.clone(),
                visited_at: visit.visited_at,
            })
            .collect()
    }

    /// Records a finished page load. Blank and internal pages are ignored.
    pub fn record_visit(&self, title: String, address: String) -> bool {
        let mut profile = self.profile();
        let changed = profile.record_visit(&title, &address);
        if changed {
            self.save(&profile);
        }
        changed
    }

    /// Removes every visit to the address. Returns whether anything changed.
    pub fn remove_visit(&self, address: String) -> bool {
        let mut profile = self.profile();
        let before = profile.history.len();
        profile.history.retain(|visit| visit.url != address);
        let changed = profile.history.len() != before;
        if changed {
            self.save(&profile);
        }
        changed
    }

    pub fn clear_history(&self) {
        let mut profile = self.profile();
        if profile.history.is_empty() {
            return;
        }
        profile.clear_history(None);
        self.save(&profile);
    }
}

fn bookmark(page: &Link, folder: Option<String>) -> MobileBookmark {
    MobileBookmark {
        title: page.title.clone(),
        address: page.url.clone(),
        folder,
    }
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
    use super::*;

    fn library_in(folder: &Path) -> MobileLibrary {
        MobileLibrary::new(folder.join("library.json").to_string_lossy().into_owned())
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
    fn visits_are_newest_first_and_blank_pages_are_skipped() {
        let folder = tempfile::tempdir().unwrap();
        let library = library_in(folder.path());
        assert!(library.record_visit("First".into(), "https://a.example/".into()));
        assert!(library.record_visit("Second".into(), "https://b.example/".into()));
        assert!(!library.record_visit("New tab".into(), "about:blank".into()));
        let history = library.history();
        assert_eq!(history[0].address, "https://b.example/");
        assert!(history[0].visited_at.is_some());

        assert!(library.remove_visit("https://a.example/".into()));
        assert!(!library.remove_visit("https://a.example/".into()));
        assert_eq!(library.history().len(), 1);
        library.clear_history();
        assert!(library.history().is_empty());
    }

    #[test]
    fn unreadable_library_is_kept_aside_instead_of_overwritten() {
        let folder = tempfile::tempdir().unwrap();
        let path = folder.path().join("library.json");
        fs::write(&path, "{ not json").unwrap();
        let library = library_in(folder.path());
        assert!(library.history().is_empty());
        assert!(folder.path().join("library.json.unreadable").exists());
        assert!(!path.exists());
    }
}
