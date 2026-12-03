use std::{
    collections::BTreeMap,
    sync::{Arc, Mutex},
};

use cef::*;

#[derive(Clone, PartialEq, Eq)]
pub struct Download {
    pub name: String,
    pub path: String,
    pub state: DownloadState,
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum DownloadState {
    Pending,
    Receiving(i32),
    Complete,
    Canceled,
    Interrupted,
}

#[derive(Clone, Default)]
pub(crate) struct Downloads(Arc<Mutex<BTreeMap<u32, Download>>>);

impl Downloads {
    pub(crate) fn snapshot(&self) -> Vec<Download> {
        self.0
            .lock()
            .unwrap_or_else(|error| error.into_inner())
            .values()
            .rev()
            .take(200)
            .cloned()
            .collect()
    }

    fn update(&self, item: &DownloadItem, suggested: Option<&CefString>) {
        if item.is_valid() == 0 {
            return;
        }
        let state = if item.is_complete() != 0 {
            DownloadState::Complete
        } else if item.is_canceled() != 0 {
            DownloadState::Canceled
        } else if item.is_interrupted() != 0 {
            DownloadState::Interrupted
        } else if item.is_in_progress() != 0 {
            DownloadState::Receiving(item.percent_complete())
        } else {
            DownloadState::Pending
        };
        let path = CefString::from(&item.full_path()).to_string();
        let mut entries = self.0.lock().unwrap_or_else(|error| error.into_inner());
        let entry = entries.entry(item.id()).or_insert_with(|| Download {
            name: String::new(),
            path: String::new(),
            state,
        });
        let name = suggested.map(ToString::to_string).or_else(|| {
            let name = CefString::from(&item.suggested_file_name()).to_string();
            (!name.is_empty()).then_some(name)
        });
        if let Some(name) = name {
            entry.name = name;
        }
        if !path.is_empty() {
            entry.path = path;
        }
        entry.state = state;
        while entries.len() > 200 {
            entries.pop_first();
        }
    }
}

pub(crate) fn handler(downloads: Downloads) -> DownloadHandler {
    Handler::new(downloads)
}

wrap_download_handler! {
    struct Handler { downloads: Downloads }
    impl DownloadHandler {
        fn can_download(
            &self,
            _browser: Option<&mut Browser>,
            _url: Option<&CefString>,
            _method: Option<&CefString>,
        ) -> i32 {
            1
        }

        fn on_before_download(
            &self,
            _browser: Option<&mut Browser>,
            item: Option<&mut DownloadItem>,
            name: Option<&CefString>,
            callback: Option<&mut BeforeDownloadCallback>,
        ) -> i32 {
            if let Some(item) = item {
                self.downloads.update(item, name);
            }
            if let Some(callback) = callback {
                callback.cont(None, 1);
            }
            1
        }

        fn on_download_updated(
            &self,
            _browser: Option<&mut Browser>,
            item: Option<&mut DownloadItem>,
            _callback: Option<&mut DownloadItemCallback>,
        ) {
            if let Some(item) = item {
                self.downloads.update(item, None);
            }
        }
    }
}
