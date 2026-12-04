use std::{collections::VecDeque, path::PathBuf};

use browser_core::DownloadPreferences;

#[derive(Default)]
pub(crate) struct Completions(VecDeque<Completion>);

struct Completion {
    browser: i32,
    show: bool,
    path: Option<PathBuf>,
}

impl Completions {
    pub(super) fn push(&mut self, browser: i32, path: PathBuf, settings: &DownloadPreferences) {
        let show = settings.show_on_completion;
        let path = (path.is_absolute() && settings.opens_automatically(&path)).then_some(path);
        if show || path.is_some() {
            self.0.push_back(Completion {
                browser,
                show,
                path,
            });
            if self.0.len() > 200 {
                self.0.pop_front();
            }
        }
    }

    pub(super) fn take(&mut self, owns: impl Fn(i32) -> bool) -> (bool, Vec<PathBuf>) {
        let mut show = false;
        let mut files = Vec::new();
        self.0.retain_mut(|completion| {
            if owns(completion.browser) {
                show |= completion.show;
                files.extend(completion.path.take());
                false
            } else {
                true
            }
        });
        (show, files)
    }
}
