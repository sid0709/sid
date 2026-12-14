use super::*;

impl BrowserWindow {
    pub(super) fn poll_one_scheduled(
        &mut self,
        mut hosted: Hosted,
        profile: u64,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if let Some(reason) = hosted.failure.take() {
            self.finish_scheduled(hosted, (RunStatus::Failed, reason), window, cx);
            return;
        }
        let tab = self.tabs.iter().find(|tab| tab.id == hosted.tab);
        if self.closing || !self.uses_ai() || tab.is_none() {
            let reason = t("Stopped by you.").to_owned();
            self.finish_scheduled(hosted, (RunStatus::Stopped, reason), window, cx);
            return;
        }
        let address = tab.map(|tab| tab.address.clone()).unwrap_or_default();
        let loading = tab.is_some_and(|tab| tab.navigation.loading);
        if tab.is_some_and(|tab| tab.renderer_exit.is_some()) {
            let reason = t("The run’s page stopped responding.").to_owned();
            self.finish_scheduled(hosted, (RunStatus::Failed, reason), window, cx);
            return;
        }
        if crate::app::schedules::take_stop(cx, profile, &hosted.record) {
            let reason = t("Stopped by you.").to_owned();
            self.finish_scheduled(hosted, (RunStatus::Stopped, reason), window, cx);
            return;
        }
        // The page left the task's sites: the run ends there.
        if address != NEW_TAB && !address_allowed(&hosted.sites, &address) {
            let reason = crate::locale::phrase(
                "The task went to a page outside its sites ({}), so it was stopped.",
                &[&address],
            );
            self.finish_scheduled(hosted, (RunStatus::Stopped, reason), window, cx);
            return;
        }
        // What the person decided meanwhile.
        let ids: Vec<String> = hosted
            .waiting
            .iter()
            .map(|waiting| waiting.id.clone())
            .collect();
        let paused = hosted.paused.load(Ordering::Acquire);
        if !paused && !ids.is_empty() {
            for (id, allow) in crate::app::schedules::take_decisions(cx, profile, &ids) {
                if let Some(at) = hosted.waiting.iter().position(|waiting| waiting.id == id) {
                    let waiting = hosted.waiting.remove(at);
                    let allow = allow
                        && !loading
                        && approval_is_current(Some(&address), &waiting.address, &hosted.sites);
                    match waiting.slot {
                        Slot::Browser(reply) => {
                            let _ = reply.send(allow);
                        }
                        Slot::Question(question) => {
                            let _ = hosted.run.send(RunCommand::Answer {
                                id: question,
                                text: if allow { "Yes" } else { "No" }.into(),
                                allow: Some(allow),
                            });
                        }
                    }
                    crate::app::schedules::answered(cx, profile, &id, &hosted.record);
                }
            }
        }
        // What the run asks of the person.
        while let Ok(request) = hosted.asks.try_recv() {
            let id = self.next_approval(&mut hosted);
            let approval = Approval {
                id: id.clone(),
                run: hosted.record.clone(),
                schedule: hosted.schedule.clone(),
                title: hosted.title.clone(),
                what: request.ask.words().into(),
                detail: request.detail,
                page: request.page.clone(),
                asked: crate::app::schedules::now(),
            };
            if crate::app::schedules::ask(cx, profile, approval) {
                hosted.waiting.push(Waiting {
                    id,
                    address: request.page,
                    slot: Slot::Browser(request.reply),
                });
            } else {
                // Too many wait already: this one is refused, and the run goes on.
                let _ = request.reply.send(false);
            }
        }
        // What the run reports.
        for _ in 0..32 {
            let event =
                match next_background_event(&hosted.run.events, &mut hosted.deferred, paused) {
                    Ok(Some(event)) => event,
                    Ok(None) => break,
                    Err(_) => {
                        let reason = t("Sid’s connection to the task closed.").to_owned();
                        self.finish_scheduled(hosted, (RunStatus::Failed, reason), window, cx);
                        return;
                    }
                };
            let Some(event) = hosted
                .run
                .dispatch(event, &mut self.engine, &mut self.tabs, false)
            else {
                continue;
            };
            match event {
                Event::Told(Told::Progress(text)) | Event::Told(Told::Action(text)) => {
                    note(&mut hosted, &text)
                }
                Event::Told(Told::Note { text, .. }) => note(&mut hosted, &text),
                Event::Told(Told::Question(question)) => {
                    if !hosted.questions.insert(question.id.clone()) {
                        continue;
                    }
                    if question.needs_decision() && !question.tool {
                        let id = self.next_approval(&mut hosted);
                        let approval = Approval {
                            id: id.clone(),
                            run: hosted.record.clone(),
                            schedule: hosted.schedule.clone(),
                            title: hosted.title.clone(),
                            what: "Agree to something that cannot be taken back".into(),
                            detail: question.text.clone(),
                            page: address.clone(),
                            asked: crate::app::schedules::now(),
                        };
                        if crate::app::schedules::ask(cx, profile, approval) {
                            hosted.waiting.push(Waiting {
                                id,
                                address: address.clone(),
                                slot: Slot::Question(question.id.clone()),
                            });
                        } else {
                            let _ = hosted.run.send(RunCommand::Answer {
                                id: question.id.clone(),
                                text: "No".into(),
                                allow: Some(false),
                            });
                        }
                    } else {
                        // A question for a detail of the person's: nobody is there to answer it.
                        let _ = hosted.run.send(RunCommand::Skip {
                            id: question.id.clone(),
                        });
                    }
                }
                Event::Told(Told::Paused(message)) | Event::Told(Told::Awaiting(message)) => {
                    // The run waits for the person to decide something above, or it needs them
                    // for what no approval covers: it ends there.
                    if hosted.waiting.is_empty() {
                        let reason = format!("{}: {message}", t(NEEDS_YOU));
                        self.finish_scheduled(hosted, (RunStatus::Stopped, reason), window, cx);
                        return;
                    }
                }
                Event::Finished(result) => {
                    let ending = match result {
                        Ok(text) => (RunStatus::Completed, text),
                        Err(reason) if reason == "Stopped." => {
                            (RunStatus::Stopped, t("Stopped by you.").to_owned())
                        }
                        Err(reason) => (RunStatus::Failed, reason),
                    };
                    self.finish_scheduled(hosted, ending, window, cx);
                    return;
                }
                _ => {}
            }
        }
        if let Some(item) = self.tabs.iter().find(|item| item.id == hosted.tab) {
            let address = item.address.clone();
            hosted.run.note_visit(hosted.tab, &address);
        }
        self.runs.scheduled.push(hosted);
    }

    fn next_approval(&self, hosted: &mut Hosted) -> String {
        hosted.counter += 1;
        format!("{}#{}", hosted.record, hosted.counter)
    }

    /// The run is over: its tab goes, and the app keeps what it found and tells the person.
    pub(super) fn finish_scheduled(
        &mut self,
        hosted: Hosted,
        ending: (RunStatus, String),
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let tab = self.retire_scheduled(hosted, ending, cx);
        self.close_tabs(&[tab], window, cx);
        cx.notify();
    }
}
