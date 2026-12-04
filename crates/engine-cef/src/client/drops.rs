//! Files dragged onto Sid's settings pages. A page cannot see where a dropped file is; the browser
//! can, so the paths of a drag over one of Sid's own pages are kept until the app asks for them.

use std::{
    path::PathBuf,
    sync::{Arc, Mutex},
};

use cef::*;

#[derive(Clone, Default)]
pub(crate) struct Drops(Arc<Mutex<Vec<PathBuf>>>);

impl Drops {
    /// The files of the last drag over a settings page, once.
    pub(crate) fn take(&self) -> Vec<PathBuf> {
        std::mem::take(&mut *self.0.lock().unwrap_or_else(|error| error.into_inner()))
    }

    fn keep(&self, files: Vec<PathBuf>) {
        *self.0.lock().unwrap_or_else(|error| error.into_inner()) = files;
    }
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
