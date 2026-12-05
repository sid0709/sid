use std::sync::mpsc;

use browser_core::{EditCommand, TabId};
use cef::{CefString, ImplBrowserHost as _, ImplTaskManager as _, TaskInfo, task_manager_get};

use super::Engine;

pub struct BrowserTask {
    pub id: i64,
    pub title: String,
    pub cpu: f64,
    pub bytes: i64,
    pub can_end: bool,
}

impl Engine {
    /// Lets a site load over HTTP in this window until Sid quits, after HTTPS failed and the
    /// person chose to continue.
    pub fn allow_http(&self, host: &str) {
        self.https.allow_http(host);
    }

    pub fn set_audio_muted(&self, id: TabId, muted: bool) {
        if let Some(page) = self.pages.get(&id) {
            page.set_audio_muted(muted);
        }
    }

    pub fn inspect(&mut self, id: TabId, x: i32, y: i32) -> std::io::Result<()> {
        if !crate::policy::allows_devtools() {
            return Err(std::io::Error::other(
                "Developer tools are turned off by your organization.",
            ));
        }
        if let Some(page) = self.pages.get_mut(&id) {
            page.inspect(x, y)?;
        }
        Ok(())
    }

    /// Adds the page's style rules now, after a change to them, as a load would.
    pub fn apply_page_styles(&self, id: TabId) {
        if let Some(page) = self.pages.get(&id)
            && let Some(script) = self.styles.script_for(&page.address())
        {
            page.run_page_script(&script);
        }
    }

    pub fn run_page_script(&self, id: TabId, script: &str) {
        if let Some(page) = self.pages.get(&id) {
            page.run_page_script(script);
        }
    }

    /// What this window's pages reported through the page bridge since the last call. Reports
    /// of other windows' pages stay queued for them.
    pub fn take_page_events(&self) -> Vec<(TabId, crate::PageEvent)> {
        crate::page_bridge::take(|browser| {
            self.pages
                .iter()
                .find(|(_, page)| page.browser_id() == browser)
                .map(|(id, _)| *id)
        })
    }

    /// Replaces the misspelled word the page's menu was opened on.
    pub fn replace_misspelling(&self, id: TabId, word: &str) {
        if let Some(host) = self.pages.get(&id).and_then(|page| page.host()) {
            host.replace_misspelling(Some(&CefString::from(word)));
        }
    }

    pub fn edit_context(&self, id: TabId, frame: &str, command: EditCommand) {
        if let Some(page) = self.pages.get(&id) {
            page.edit_context(frame, command);
        }
    }

    pub fn page_source(&self, id: TabId) -> Option<mpsc::Receiver<String>> {
        let (sender, receiver) = mpsc::channel();
        self.pages.get(&id)?.source(sender).then_some(receiver)
    }

    pub fn download_with_prompt(&self, id: TabId, address: &str) {
        if let Some(page) = self.pages.get(&id) {
            self.downloads.prompt_for(address);
            if !page.download(address) {
                self.downloads.clear_prompt(address);
            }
        }
    }

    pub fn tab_memory(&self, id: TabId) -> Option<u64> {
        let browser = self.pages.get(&id)?.browser_id();
        let manager = task_manager_get()?;
        let task = manager.task_id_for_browser_id(browser);
        let mut info = TaskInfo::default();
        (manager.task_info(task, Some(&mut info)) != 0)
            .then(|| u64::try_from(info.memory).ok())
            .flatten()
    }

    pub fn browser_tasks() -> Vec<BrowserTask> {
        let Some(manager) = task_manager_get() else {
            return Vec::new();
        };
        let mut ids = vec![0; manager.tasks_count()];
        if manager.task_ids_list(Some(&mut ids)) == 0 {
            return Vec::new();
        }
        ids.into_iter()
            .filter_map(|id| {
                let mut info = TaskInfo::default();
                (manager.task_info(id, Some(&mut info)) != 0).then(|| BrowserTask {
                    id,
                    title: info.title.to_string(),
                    cpu: info.cpu_usage,
                    bytes: info.memory,
                    can_end: info.is_killable != 0,
                })
            })
            .collect()
    }

    pub fn end_browser_task(id: i64) {
        if let Some(manager) = task_manager_get() {
            let mut info = TaskInfo::default();
            if manager.task_info(id, Some(&mut info)) != 0 && info.is_killable != 0 {
                manager.kill_task(id);
            }
        }
    }
}
