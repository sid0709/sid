use std::sync::mpsc;

use browser_core::{EditCommand, TabId};
use cef::{CefString, ImplBrowserHost as _, ImplTaskManager as _};

use super::{
    Engine,
    task_info::{self, TaskKind},
    task_notes, task_watch,
};
use crate::{Viewport, devtools::DevToolsPanel};

#[derive(Clone, Debug)]
pub struct BrowserTask {
    pub id: i64,
    /// What Chromium calls the task, as its task manager does: "Tab: Hacker News", "GPU Process".
    pub title: String,
    pub kind: TaskKind,
    /// The share of the processors the task's process takes, 100 being one of them.
    pub cpu: f64,
    /// The memory the task's process takes, or -1 while Chromium has not measured it. Tasks that
    /// share a process share it.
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

    /// Opens Developer Tools for a tab's page, with the element at (`x`, `y`) of the page
    /// selected (the page menu's Inspect). They dock beside the page once the window has made
    /// room for them (`place_devtools`) on macOS and Windows, and open in Chromium's own window
    /// on Linux.
    pub fn inspect(&mut self, id: TabId, x: i32, y: i32) -> std::io::Result<()> {
        self.open_tools(id, DevToolsPanel::Elements, Some((x, y)))
    }

    /// Opens Developer Tools for a tab's page on `panel`, or brings them forward if they are up.
    pub fn open_devtools(&mut self, id: TabId, panel: DevToolsPanel) -> std::io::Result<()> {
        self.open_tools(id, panel, None)
    }

    /// Turns the front-end's switch for picking an element out of the page, opening the tools if
    /// they are not up.
    pub fn inspect_elements(&mut self, id: TabId) -> std::io::Result<()> {
        self.check_devtools_allowed()?;
        if let Some(page) = self.pages.get_mut(&id) {
            page.pick_element()?;
        }
        Ok(())
    }

    fn open_tools(
        &mut self,
        id: TabId,
        panel: DevToolsPanel,
        point: Option<(i32, i32)>,
    ) -> std::io::Result<()> {
        self.check_devtools_allowed()?;
        if let Some(page) = self.pages.get_mut(&id) {
            page.open_devtools(panel, point)?;
        }
        Ok(())
    }

    fn check_devtools_allowed(&self) -> std::io::Result<()> {
        if crate::policy::allows_devtools() {
            Ok(())
        } else {
            Err(std::io::Error::other(
                "Developer tools are turned off by your organization.",
            ))
        }
    }

    pub fn close_devtools(&mut self, id: TabId) {
        if let Some(page) = self.pages.get_mut(&id) {
            page.close_devtools();
        }
    }

    /// Whether a tab's Developer Tools are up, or asked for and on their way.
    pub fn devtools_open(&self, id: TabId) -> bool {
        self.pages.get(&id).is_some_and(|page| page.devtools_open())
    }

    /// Whether the tools dock beside the page on this system, so that the window makes room for
    /// them. Where they do not, they open in a window of Chromium's own.
    pub const fn devtools_docked() -> bool {
        cfg!(any(target_os = "macos", target_os = "windows"))
    }

    /// Puts a tab's docked tools where the window made room for them, or takes them off with
    /// `None`. Called as often as the page is shown. An error is tools that could not be
    /// started: they are given up.
    pub fn place_devtools(&mut self, id: TabId, bounds: Option<Viewport>) -> std::io::Result<()> {
        match self.pages.get_mut(&id) {
            Some(page) => page.place_devtools(bounds),
            None => Ok(()),
        }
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

    pub fn history_text(
        &self,
        id: TabId,
        address: &str,
        script: &str,
    ) -> Option<mpsc::Receiver<String>> {
        if self.guest {
            return None;
        }
        self.pages.get(&id)?.history_text(address, script)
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
        self.download(id, address, true);
    }

    /// Downloads the file at `address` from a tab's page, asking where it is to go or not, whatever the person's preference
    /// says. False when the tab has no page to do it, or the address is none of the web's.
    pub fn download(&self, id: TabId, address: &str, asks: bool) -> bool {
        let Some(page) = self.pages.get(&id) else {
            return false;
        };
        self.downloads.prompt_for(address, asks);
        let begun = page.download(address);
        if !begun {
            self.downloads.clear_prompt(address);
        }
        begun
    }

    /// The memory a tab's page takes, as Chromium's task manager measures it: its process's, which
    /// the tabs that share the process share. None for a tab with no page, and until the task
    /// manager has measured it, which takes a moment after it is first asked (`watch_tasks`).
    pub fn tab_memory(&self, id: TabId) -> Option<u64> {
        let browser = self.pages.get(&id)?.browser_id();
        task_watch::read(|manager| {
            let task = manager.task_id_for_browser_id(browser);
            let memory = task_info::details(manager, task).map(|task| task.memory);
            task_notes::tab(task, memory);
            memory
        })
        .flatten()
        .and_then(task_watch::measured)
    }

    /// The task of a tab's page as the task manager lists it (`browser_tasks`): the one a row of
    /// the list is matched to its tab by. None for a tab with no page, and while Chromium has not
    /// listed the page's task yet.
    pub fn task_of_tab(&self, id: TabId) -> Option<i64> {
        let browser = self.pages.get(&id)?.browser_id();
        task_watch::read(|manager| manager.task_id_for_browser_id(browser)).filter(|task| *task >= 0)
    }

    /// Has Chromium's task manager measure from now on, ahead of a read that is about to come: a
    /// task's memory is there a moment after the first ask, not at once. It goes on measuring for
    /// a while after the last read, and stops when nobody asks.
    pub fn watch_tasks() {
        task_watch::read(|_| ());
    }

    pub fn browser_tasks() -> Vec<BrowserTask> {
        let (listed, tasks) = task_watch::read(|manager| {
            let mut ids = vec![0; manager.tasks_count()];
            if manager.task_ids_list(Some(&mut ids)) == 0 {
                return (0, Vec::new());
            }
            let tasks: Vec<BrowserTask> = ids
                .iter()
                .filter_map(|&id| {
                    task_info::details(manager, id).map(|task| BrowserTask {
                        id,
                        title: task.title,
                        kind: task.kind,
                        cpu: task.cpu,
                        bytes: task_watch::measured(task.memory)
                            .and_then(|bytes| i64::try_from(bytes).ok())
                            .unwrap_or(-1),
                        can_end: task.can_end,
                    })
                })
                .collect();
            (ids.len(), tasks)
        })
        .unwrap_or_default();
        task_notes::listing(listed, &tasks);
        tasks
    }

    pub fn end_browser_task(id: i64) {
        task_watch::read(|manager| {
            if task_info::details(manager, id).is_some_and(|task| task.can_end) {
                manager.kill_task(id);
            }
        });
    }
}
