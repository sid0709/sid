use super::*;

impl BrowserWindow {
    pub(crate) fn run_slot_available(&self) -> bool {
        self.run_slots_in_use() < MAX_ACTIVE
    }

    pub(crate) fn background_run_owns(&self, tab: TabId) -> bool {
        self.runs.owns(tab)
    }

    pub(in crate::window) fn foreground_run_owns(&self, tab: TabId) -> bool {
        self.sidebar.owns_tab(tab) || self.full_run.as_ref().is_some_and(|run| run.owns(tab))
    }

    pub(super) fn run_slots_in_use(&self) -> usize {
        in_use(
            self.runs.active.len(),
            self.runs.scheduled.len(),
            self.sidebar.tasks_on() + usize::from(self.full_run.is_some()),
        )
    }

    pub(super) fn start_parallel_run(&mut self, cx: &mut Context<Self>) {
        let prompt = self.runs.input.read(cx).text().trim().to_owned();
        if prompt.is_empty() || !self.uses_ai() || self.full_agent || self.closing {
            return;
        }
        if !self.run_slot_available() {
            self.runs.error = Some(t("All background run slots are in use.").into());
            cx.notify();
            return;
        }
        let Some((front, address, host, container)) = self.tabs.active().and_then(|tab| {
            let address = url::Url::parse(&tab.address).ok()?;
            if !address.username().is_empty() || address.password().is_some() {
                return None;
            }
            Some((
                tab.id,
                tab.address.clone(),
                browser_core::web_host(&tab.address)?,
                tab.container.clone(),
            ))
        }) else {
            self.runs.error = Some(t("Open a website to start a background run.").into());
            cx.notify();
            return;
        };
        let prompt: String = prompt.chars().take(MAX_PROMPT_CHARS).collect();
        let tab = self.tabs.keep_selection(|tabs| {
            let tab = tabs.open_after(front, NEW_TAB.into());
            tabs.activate(front);
            tab
        });
        if container.is_some() && self.tabs.set_container(tab, container.clone()) {
            self.engine.set_container(tab, container.as_deref());
        }
        let hub = cx.global::<AgentHub>();
        match Run::start_parallel(tab, &prompt, address, hub, &self.profile.preferences) {
            Ok(Started {
                run,
                asks,
                folder,
                paused,
            }) => {
                self.runs.active.push(BackgroundRun {
                    title: prompt
                        .lines()
                        .next()
                        .unwrap_or_default()
                        .chars()
                        .take(120)
                        .collect(),
                    sites: vec![host],
                    run,
                    asks,
                    directory: hub.runs_folder().join(&folder),
                    trace: folder,
                    paused,
                    deferred: None,
                    approval: None,
                    next_approval: 0,
                    questions: HashSet::new(),
                    step: t("Preparing the task").into(),
                    failure: None,
                });
                self.runs
                    .input
                    .update(cx, |input, cx| input.set_text("", cx));
                self.runs.error = None;
            }
            Err(error) => {
                self.tabs.close(tab);
                self.engine.close(tab);
                self.runs.error = Some(error);
            }
        }
        cx.notify();
    }

    pub(in crate::window) fn park_parallel_runs(
        &mut self,
        window: &Window,
        shown: &[Option<TabId>],
    ) {
        if self.runs.active.is_empty() {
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
        for task in &mut self.runs.active {
            let id = task.run.tab;
            if shown.contains(&Some(id)) {
                continue;
            }
            if let Some(tab) = self.tabs.iter().find(|tab| tab.id == id)
                && (tab.address != NEW_TAB || self.engine.has_page(id))
                && let Err(error) =
                    self.engine
                        .prepare_background(id, &tab.address, parent, viewport)
            {
                task.failure = Some(error.to_string());
            }
        }
    }

    pub(in crate::window) fn poll_parallel_runs(&mut self, cx: &mut Context<Self>) {
        if !self.runs.has_background() {
            return;
        }
        if self.closing || !self.uses_ai() {
            self.runs.stop(&mut self.engine, &mut self.tabs);
            cx.notify();
            return;
        }
        let mut changed = false;
        for at in (0..self.runs.active.len()).rev() {
            let task = &mut self.runs.active[at];
            let (ending, update) = task.poll(&mut self.engine, &mut self.tabs);
            changed |= update;
            if let Some(ending) = ending {
                self.runs
                    .finish(at, ending, &mut self.engine, &mut self.tabs);
                changed = true;
            }
        }
        if self.runs.last_elapsed_refresh.elapsed().as_secs() >= 1 {
            self.runs.last_elapsed_refresh = Instant::now();
            changed |= self.sidebar.is_runs_open();
        }
        if changed {
            cx.notify();
        }
    }

    pub(in crate::window) fn parallel_popup(
        &mut self,
        tab: TabId,
        popup: Option<TabId>,
        address: &str,
    ) -> bool {
        let Some(task) = self.runs.find(tab) else {
            return false;
        };
        if let Some(popup) = popup {
            self.engine.refuse_popup(popup);
        }
        if task.approval.is_none()
            && !task.paused.load(Ordering::Acquire)
            && task.run.follows_popup(tab)
            && address_allowed(&task.sites, address)
        {
            self.engine
                .command(tab, NavigationCommand::Load(address.to_owned()));
        }
        true
    }

    pub(super) fn cancel_parallel_run(&mut self, tab: TabId, cx: &mut Context<Self>) {
        if let Some(at) = self.runs.active.iter().position(|task| task.run.tab == tab) {
            self.runs
                .finish(at, Ending::Cancelled, &mut self.engine, &mut self.tabs);
            cx.notify();
        }
    }

    pub(super) fn toggle_parallel_pause(&mut self, tab: TabId, cx: &mut Context<Self>) {
        if let Some(task) = self.runs.find(tab) {
            task.paused.fetch_xor(true, Ordering::AcqRel);
            cx.notify();
        }
    }

    pub(super) fn answer_parallel_run(
        &mut self,
        tab: TabId,
        id: u64,
        allow: bool,
        cx: &mut Context<Self>,
    ) {
        let address = self
            .tabs
            .iter()
            .find(|item| item.id == tab && !item.navigation.loading)
            .map(|item| item.address.clone());
        let Some(task) = self.runs.find(tab) else {
            return;
        };
        if task.paused.load(Ordering::Acquire) {
            return;
        }
        if let Some(question) = take_approval(&mut task.approval, id) {
            let allow =
                allow && approval_is_current(address.as_deref(), &question.address, &task.sites);
            match question.decision {
                Decision::Browser(reply) => {
                    let _ = reply.send(allow);
                }
                Decision::Question(id) => {
                    let _ = task.run.send(Command::Answer {
                        id,
                        text: if allow { "Yes" } else { "No" }.into(),
                        allow: Some(allow),
                    });
                }
            }
            cx.notify();
        }
    }
}
