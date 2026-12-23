//! The windows of their own that the pages of runs open, as for a sign-in or a payment: the run goes on in it, and is back in the tab
//! it came from once the window closes itself (`window/page_popups.rs`, `agent/tabs.rs`).

use browser_core::{TabId, Tabs};

use super::{Run, Sidebar};

impl Sidebar {
    /// Whether a run of this window's chats, or a part of its task, made the page of `tab` open a window of its own. One that
    /// waits for the person does nothing on its page; its parts go on.
    pub(crate) fn opened_window(&self, tab: TabId) -> bool {
        let parts = self.every_run().flat_map(Run::part_runs);
        self.runs_at_work()
            .chain(parts)
            .any(|run| run.opened_window(tab))
    }

    /// The run in the tab `opener` goes on in the window its page opened, which is in the tab `popup`.
    pub(crate) fn run_goes_to_window(&mut self, opener: TabId, popup: TabId, tabs: &mut Tabs) {
        for run in self.every_run_mut() {
            if run.tab == opener {
                run.goes_to_window(popup, tabs);
                return;
            }
            if let Some(part) = run.part_runs_mut().find(|part| part.tab == opener) {
                part.goes_to_window(popup, tabs);
                return;
            }
        }
    }

    /// The page in the tab `closed` closed itself: a run that was in it goes back to the tab it came from.
    pub(crate) fn run_leaves_closed(&mut self, closed: TabId, tabs: &mut Tabs) {
        for run in self.every_run_mut() {
            run.leaves_closed(closed, tabs);
            for part in run.part_runs_mut() {
                part.leaves_closed(closed, tabs);
            }
        }
    }
}
