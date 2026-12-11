use super::*;

impl RunManager {
    pub(in crate::window) fn new(cx: &mut Context<BrowserWindow>) -> Self {
        Self {
            scheduled: Vec::new(),
            input: cx.new(|cx| {
                AddressBar::with_placeholder(cx, "", t("Describe a background task")).multiline(5)
            }),
            active: Vec::new(),
            finished: VecDeque::new(),
            error: None,
            last_elapsed_refresh: Instant::now(),
        }
    }

    pub(in crate::window) fn has_background(&self) -> bool {
        !self.scheduled.is_empty() || !self.active.is_empty()
    }

    pub(in crate::window) fn owns(&self, tab: TabId) -> bool {
        self.active.iter().any(|task| task.run.tab == tab)
            || self.scheduled.iter().any(|task| task.tab == tab)
    }

    pub(in crate::window) fn load_failed(&mut self, tab: TabId, reason: &str) {
        if let Some(task) = self.find(tab) {
            task.run.report_load_failure(tab, reason);
        } else if let Some(task) = self.scheduled.iter_mut().find(|task| task.tab == tab) {
            task.run.report_load_failure(tab, reason);
        }
    }

    pub(super) fn find(&mut self, tab: TabId) -> Option<&mut BackgroundRun> {
        self.active.iter_mut().find(|task| task.run.tab == tab)
    }

    pub(super) fn finish(
        &mut self,
        at: usize,
        mut ending: Ending,
        engine: &mut Engine,
        tabs: &mut browser_core::Tabs,
    ) {
        let task = self.active.remove(at);
        let tab = task.run.tab;
        let elapsed = task.run.elapsed();
        task.run.cleanup(engine, tabs);
        engine.release_background(tab);
        ending.limit();
        let result = SavedResult { ending, elapsed };
        if let Err(error) = result.write(&task.directory) {
            eprintln!("Sid: could not save the background run result: {error}");
        }
        self.finished.push_front(FinishedRun {
            tab,
            title: task.title,
            trace: task.trace,
            result,
        });
        self.finished.truncate(MAX_FINISHED);
    }

    pub(in crate::window) fn stop(&mut self, engine: &mut Engine, tabs: &mut browser_core::Tabs) {
        while !self.active.is_empty() {
            self.finish(self.active.len() - 1, Ending::Cancelled, engine, tabs);
        }
    }
}

/// The run slots taken: the Runs panel's runs, the scheduled ones, and the runs of the agent
/// panel's chats and the Full Agent (`foreground`, however many tabs they are in).
pub(super) fn in_use(background: usize, scheduled: usize, foreground: usize) -> usize {
    background + scheduled + foreground
}

pub(super) fn take_approval(pending: &mut Option<Approval>, id: u64) -> Option<Approval> {
    pending.take_if(|approval| approval.id == id)
}

pub(in crate::window) fn approval_is_current(
    address: Option<&str>,
    approved_address: &str,
    sites: &[String],
) -> bool {
    address == Some(approved_address) && address_allowed(sites, approved_address)
}

/// While paused, holds a browser request with its reply channel so it can be dispatched
/// exactly once after the run resumes.
pub(in crate::window) fn next_background_event(
    events: &Receiver<Event>,
    deferred: &mut Option<Event>,
    paused: bool,
) -> Result<Option<Event>, TryRecvError> {
    if paused && deferred.is_some() {
        return Ok(None);
    }
    let event = if let Some(event) = deferred.take() {
        event
    } else {
        match events.try_recv() {
            Ok(event) => event,
            Err(TryRecvError::Empty) => return Ok(None),
            Err(error) => return Err(error),
        }
    };
    if paused && matches!(event, Event::Page(_, _) | Event::Navigate(_, _)) {
        *deferred = Some(event);
        return Ok(None);
    }
    Ok(Some(event))
}
