use super::*;

impl BrowserWindow {
    /// Whether this window can take a scheduled run now.
    pub(crate) fn can_host_scheduled(&self) -> bool {
        !self.closing
            && self.profile_id.is_some()
            && self.uses_ai()
            && self.run_slot_available()
            && !self.private_lock.locked()
    }

    /// Starts a scheduled task's run in a tab of its own, behind the one in front.
    pub(crate) fn start_scheduled(
        &mut self,
        task: &Schedule,
        occurrence: Moment,
        now: Moment,
        _window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Result<RunRecord, StartError> {
        if !self.can_host_scheduled() {
            return Err(StartError::Busy);
        }
        let front = self.tabs.active().map(|tab| tab.id);
        let tab = self.tabs.keep_selection(|tabs| {
            let tab = tabs.open(NEW_TAB.into());
            if let Some(front) = front {
                tabs.activate(front);
            }
            tab
        });
        let started = Run::start_unattended(
            tab,
            &task.prompt,
            task.sites.clone(),
            cx.global::<AgentHub>(),
            &self.profile.preferences,
        );
        match started {
            Ok(Started {
                run,
                asks,
                folder,
                paused,
            }) => {
                let record = RunRecord::started(&task.id, &task.title(), occurrence, now);
                self.runs.scheduled.push(Hosted {
                    schedule: task.id.clone(),
                    title: task.title(),
                    sites: task.sites.clone(),
                    record: record.id.clone(),
                    folder,
                    tab,
                    run,
                    asks,
                    waiting: Vec::new(),
                    questions: HashSet::new(),
                    steps: Vec::new(),
                    counter: 0,
                    failure: None,
                    paused,
                    deferred: None,
                });
                cx.notify();
                Ok(record)
            }
            Err(error) => {
                self.tabs.close(tab);
                Err(StartError::Failed(error))
            }
        }
    }

    /// A page the scheduled run's tab opened (a link that opens a tab, a popup): it is followed in
    /// the tab when the run just clicked, and refused otherwise, and never opened beside the tab the
    /// person is looking at. False when the page is not the run's.
    pub(in crate::window) fn scheduled_popup(
        &mut self,
        opener: TabId,
        popup: Option<TabId>,
        address: &str,
    ) -> bool {
        let Some(hosted) = self
            .runs
            .scheduled
            .iter()
            .find(|hosted| hosted.tab == opener)
        else {
            return false;
        };
        let followed = !hosted.paused.load(Ordering::Acquire)
            && hosted.waiting.is_empty()
            && hosted.run.follows_popup(opener);
        if let Some(popup) = popup {
            self.engine.refuse_popup(popup);
        }
        if followed
            && address_allowed(&hosted.sites, address)
            && let Some(address) = web_address(address)
        {
            self.engine
                .command(opener, browser_core::NavigationCommand::Load(address));
        }
        true
    }

    pub(in crate::window) fn scheduled_run_views(
        &self,
    ) -> impl Iterator<Item = ScheduledRunView<'_>> {
        self.runs.scheduled.iter().map(|run| ScheduledRunView {
            tab: run.tab,
            title: &run.title,
            step: run.steps.last().map_or("", String::as_str),
            waiting: !run.waiting.is_empty(),
            paused: run.paused.load(Ordering::Acquire),
            elapsed: run.run.elapsed(),
        })
    }

    pub(in crate::window) fn toggle_scheduled_pause(&mut self, tab: TabId, cx: &mut Context<Self>) {
        if let Some(run) = self.runs.scheduled.iter().find(|run| run.tab == tab) {
            run.paused.fetch_xor(true, Ordering::AcqRel);
            cx.notify();
        }
    }

    pub(in crate::window) fn cancel_scheduled_run(
        &mut self,
        tab: TabId,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if let Some(at) = self.runs.scheduled.iter().position(|run| run.tab == tab) {
            let run = self.runs.scheduled.remove(at);
            self.finish_scheduled(
                run,
                (RunStatus::Stopped, t("Stopped by you.").to_owned()),
                window,
                cx,
            );
        }
    }

    /// Parks the run's page out of the window so that it works while another tab is in front.
    pub(in crate::window) fn park_scheduled(&mut self, window: &Window, shown: &[Option<TabId>]) {
        if self.runs.scheduled.is_empty() {
            return;
        }
        let Ok(parent) = HasWindowHandle::window_handle(window) else {
            return;
        };
        let viewport = self.viewport.bounds().unwrap_or_else(|| {
            let size = window.viewport_size();
            Viewport {
                x: 0,
                y: 0,
                width: (size.width.to_f64() as i32).max(1),
                height: (size.height.to_f64() as i32).max(1),
                scale: window.scale_factor(),
            }
        });
        for hosted in &mut self.runs.scheduled {
            let tab = hosted.tab;
            if !shown.contains(&Some(tab))
                && let Some(item) = self.tabs.iter().find(|item| item.id == tab)
                && (item.address != NEW_TAB || self.engine.has_page(tab))
                && let Err(error) =
                    self.engine
                        .prepare_background(tab, &item.address, parent, viewport)
            {
                hosted.failure = Some(error.to_string());
            }
        }
    }

    /// Carries the run on: what the person decided, what the run asks, what it reports.
    pub(in crate::window) fn poll_scheduled(
        &mut self,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let Some(profile) = self.profile_id else {
            return;
        };
        // A live run goes back at the end. Visit each original run once.
        for _ in 0..self.runs.scheduled.len() {
            let hosted = self.runs.scheduled.remove(0);
            self.poll_one_scheduled(hosted, profile, window, cx);
        }
    }
}
