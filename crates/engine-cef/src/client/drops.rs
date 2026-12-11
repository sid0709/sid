//! Files dragged onto Sid. A page cannot see where a dropped file is; the browser can, so the
//! paths of a drag are kept: those over one of Sid's settings pages until the app asks for them,
//! and those over any page so that a file the page left alone opens in a tab of its own.

use std::{
    collections::HashSet,
    path::{Path, PathBuf},
    sync::{Arc, Mutex},
};

use cef::*;
use url::Url;

#[derive(Clone, Default)]
pub(crate) struct Drops(Arc<Mutex<State>>);

#[derive(Default)]
struct State {
    /// The files of the last drag over a settings page.
    settings: Vec<PathBuf>,
    /// The files of the last drag over any page, until one of them is claimed.
    recent: Vec<PathBuf>,
    /// The addresses of files that were dropped and opened, which a tab may start at.
    approved: HashSet<String>,
}

impl Drops {
    /// The files of the last drag over a settings page, once.
    pub(crate) fn take(&self) -> Vec<PathBuf> {
        std::mem::take(&mut self.state().settings)
    }

    fn keep(&self, settings: Vec<PathBuf>, recent: Vec<PathBuf>) {
        let mut state = self.state();
        state.settings = settings;
        state.recent = recent;
    }

    /// Whether `address`, a navigation of a page's main frame, is the drop of a file the page did
    /// not take: Chromium opens a dropped file in the page it fell on. Then the addresses of every
    /// file of that drag, in the order they were dragged, are returned and approved as starting
    /// addresses; the navigation itself is for the caller to stop. Any other file address (a
    /// page cannot navigate to one, and Sid's address bar does not) is not a drop.
    pub(crate) fn claim(&self, address: &str) -> Vec<String> {
        if !address.starts_with("file:") {
            return Vec::new();
        }
        let Some(path) = Url::parse(address)
            .ok()
            .and_then(|url| url.to_file_path().ok())
        else {
            return Vec::new();
        };
        let mut state = self.state();
        if !state.recent.iter().any(|file| same_file(file, &path)) {
            return Vec::new();
        }
        let addresses: Vec<String> = std::mem::take(&mut state.recent)
            .iter()
            .filter_map(|file| Url::from_file_path(file).ok())
            .map(String::from)
            .collect();
        state.approved.extend(addresses.iter().cloned());
        addresses
    }

    /// Whether a tab may start at `address`: it is a file that was dropped on Sid.
    pub(crate) fn approves(&self, address: &str) -> bool {
        self.state().approved.contains(address)
    }

    #[cfg(test)]
    pub(crate) fn keep_for_tests(&self, files: &[&str]) {
        self.keep(Vec::new(), files.iter().map(PathBuf::from).collect());
    }

    fn state(&self) -> std::sync::MutexGuard<'_, State> {
        self.0.lock().unwrap_or_else(|error| error.into_inner())
    }
}

/// The same file: the same path, or paths that lead to one (`/var` is `/private/var` on a Mac).
fn same_file(left: &Path, right: &Path) -> bool {
    left == right
        || matches!(
            (left.canonicalize(), right.canonicalize()),
            (Ok(left), Ok(right)) if left == right
        )
}

pub(crate) fn handler(drops: Drops) -> DragHandler {
    FileDrags::new(drops)
}

wrap_drag_handler! {
    struct FileDrags { drops: Drops }
    impl DragHandler {
        fn on_drag_enter(
            &self,
            browser: Option<&mut Browser>,
            drag_data: Option<&mut DragData>,
            _mask: DragOperationsMask,
        ) -> i32 {
            let settings = browser
                .and_then(|browser| browser.main_frame())
                .is_some_and(|frame| {
                    CefString::from(&frame.url())
                        .to_string()
                        .starts_with("sid://settings")
                });
            let files: Vec<PathBuf> = match drag_data {
                Some(data) => {
                    let mut paths = CefStringList::new();
                    data.file_paths(Some(&mut paths));
                    paths.into_iter().map(PathBuf::from).collect()
                }
                None => Vec::new(),
            };
            let settings_files = if settings { files.clone() } else { Vec::new() };
            self.drops.keep(settings_files, files);
            0
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn dropped(files: &[&str]) -> Drops {
        let drops = Drops::default();
        drops.keep(Vec::new(), files.iter().map(PathBuf::from).collect());
        drops
    }

    #[test]
    fn a_dropped_file_is_claimed_with_the_files_dragged_along_with_it() {
        let drops = dropped(&["/Users/a/clip one.mp4", "/Users/a/two.mov"]);
        let claimed = drops.claim("file:///Users/a/clip%20one.mp4");
        assert_eq!(
            claimed,
            ["file:///Users/a/clip%20one.mp4", "file:///Users/a/two.mov"],
        );
        assert!(claimed.iter().all(|address| drops.approves(address)));
    }

    #[test]
    fn a_drop_is_claimed_once() {
        let drops = dropped(&["/Users/a/clip.mp4"]);
        assert_eq!(drops.claim("file:///Users/a/clip.mp4").len(), 1);
        // The tab it opens loads the same address: that is not a second drop.
        assert!(drops.claim("file:///Users/a/clip.mp4").is_empty());
        assert!(drops.approves("file:///Users/a/clip.mp4"));
    }

    #[test]
    fn a_file_address_that_was_not_dropped_is_not_claimed_or_approved() {
        let drops = dropped(&["/Users/a/clip.mp4"]);
        assert!(drops.claim("file:///etc/passwd").is_empty());
        assert!(drops.claim("https://example.org/clip.mp4").is_empty());
        assert!(drops.claim("file://").is_empty());
        assert!(!drops.approves("file:///etc/passwd"));
        assert!(
            Drops::default()
                .claim("file:///Users/a/clip.mp4")
                .is_empty()
        );
    }

    #[test]
    fn a_new_drag_forgets_the_files_of_the_one_before() {
        let drops = dropped(&["/Users/a/old.mp4"]);
        drops.keep(Vec::new(), vec![PathBuf::from("/Users/a/new.mp4")]);
        assert!(drops.claim("file:///Users/a/old.mp4").is_empty());
        assert_eq!(drops.claim("file:///Users/a/new.mp4").len(), 1);
    }

    #[test]
    fn the_settings_files_are_taken_once() {
        let drops = Drops::default();
        drops.keep(vec![PathBuf::from("/a")], vec![PathBuf::from("/a")]);
        assert_eq!(drops.take(), [PathBuf::from("/a")]);
        assert!(drops.take().is_empty());
    }
}
