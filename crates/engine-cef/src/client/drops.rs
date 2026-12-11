//! Files dragged onto Sid. A page cannot see where a dropped file is; the browser can, so the
//! paths of a drag over one of Sid's own pages are kept until the app asks for them. A file
//! dropped on any page is something else: Chromium asks to open it in a tab of its own, and the
//! files that were asked for here may be the start of such a tab.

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
    /// The addresses of files that were dropped and opened, which a tab may start at.
    approved: HashSet<String>,
}

impl Drops {
    /// The files of the last drag over a settings page, once.
    pub(crate) fn take(&self) -> Vec<PathBuf> {
        std::mem::take(&mut self.state().settings)
    }

    fn keep(&self, files: Vec<PathBuf>) {
        self.state().settings = files;
    }

    /// Takes the address of a file that Chromium asks to open in a tab because it was dropped on
    /// a page, and returns it as a tab may start at it. Chromium asks only for files that the
    /// drop gave the page's process leave to request (a page cannot name one), so any other file
    /// address is not one: neither is an address of another computer.
    pub(crate) fn approve(&self, address: &str) -> Option<String> {
        let address = local_file(address)?;
        self.state().approved.insert(address.clone());
        Some(address)
    }

    /// Takes a file dropped on Sid's own part of a window, where no page is under it, by its
    /// path, and returns its address as a tab may start at it. Only a whole path names a file.
    pub(crate) fn approve_path(&self, path: &Path) -> Option<String> {
        self.approve(Url::from_file_path(path).ok()?.as_str())
    }

    /// Whether a tab may start at `address`: it is a file that was dropped on Sid.
    pub(crate) fn approves(&self, address: &str) -> bool {
        local_file(address).is_some_and(|address| self.state().approved.contains(&address))
    }

    fn state(&self) -> std::sync::MutexGuard<'_, State> {
        self.0.lock().unwrap_or_else(|error| error.into_inner())
    }
}

/// The address of a file of this computer as one spelling of it: the one a path makes.
fn local_file(address: &str) -> Option<String> {
    let url = Url::parse(address).ok()?;
    if url.scheme() != "file" || !matches!(url.host_str(), None | Some("" | "localhost")) {
        return None;
    }
    let path = url.to_file_path().ok()?;
    // The root of the disk is no file anyone dropped.
    path.parent()?;
    Url::from_file_path(path).ok().map(String::from)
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
            let files = match drag_data {
                Some(data) if settings => {
                    let mut paths = CefStringList::new();
                    data.file_paths(Some(&mut paths));
                    paths.into_iter().map(PathBuf::from).collect()
                }
                _ => Vec::new(),
            };
            self.drops.keep(files);
            0
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_file_chromium_opens_is_approved_as_a_start_in_one_spelling() {
        let drops = Drops::default();
        let address = drops.approve("file:///Users/a/clip%20one.mp4").unwrap();
        assert_eq!(address, "file:///Users/a/clip%20one.mp4");
        assert!(drops.approves(&address));
        // The spelling Chromium reports back may differ; the file is the same.
        assert!(drops.approves("file://localhost/Users/a/clip%20one.mp4"));
        assert!(drops.approves("file:///Users/a/clip one.mp4"));
    }

    #[test]
    fn an_address_that_is_not_a_file_of_this_computer_is_not_approved() {
        let drops = Drops::default();
        for address in [
            "https://example.org/clip.mp4",
            "sid://settings",
            "about:blank",
            "file://server/share/clip.mp4",
            "file://",
            "javascript:alert(1)",
            "clip.mp4",
        ] {
            assert_eq!(drops.approve(address), None, "{address}");
            assert!(!drops.approves(address), "{address}");
        }
    }

    #[test]
    fn a_tab_may_start_only_at_a_file_that_was_approved() {
        let drops = Drops::default();
        drops.approve("file:///Users/a/one.mp4");
        assert!(drops.approves("file:///Users/a/one.mp4"));
        assert!(!drops.approves("file:///Users/a/two.mp4"));
        assert!(!drops.approves("file:///etc/passwd"));
        assert!(!Drops::default().approves("file:///Users/a/one.mp4"));
    }

    #[test]
    fn a_file_dropped_on_the_window_is_approved_by_its_whole_path() {
        let drops = Drops::default();
        let address = drops
            .approve_path(Path::new("/Users/a/clip one.mp4"))
            .unwrap();
        assert_eq!(address, "file:///Users/a/clip%20one.mp4");
        assert!(drops.approves(&address));
        assert_eq!(drops.approve_path(Path::new("clip.mp4")), None);
        assert_eq!(drops.approve_path(Path::new("/")), None);
    }

    #[test]
    fn the_settings_files_are_taken_once() {
        let drops = Drops::default();
        drops.keep(vec![PathBuf::from("/a")]);
        assert_eq!(drops.take(), [PathBuf::from("/a")]);
        assert!(drops.take().is_empty());
    }
}
