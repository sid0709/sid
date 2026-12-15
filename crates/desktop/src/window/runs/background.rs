use super::*;

impl BackgroundRun {
    pub(super) fn poll(
        &mut self,
        engine: &mut Engine,
        tabs: &mut browser_core::Tabs,
    ) -> (Option<Ending>, bool) {
        if let Some(reason) = self.failure.take() {
            return (Some(Ending::Failed(reason)), true);
        }
        let Some(tab) = tabs.iter().find(|tab| tab.id == self.run.tab) else {
            return (Some(Ending::Cancelled), true);
        };
        let address = tab.address.clone();
        if tab.renderer_exit.is_some() {
            return (
                Some(Ending::Failed(
                    t("The run’s page stopped responding.").into(),
                )),
                true,
            );
        }
        if address != NEW_TAB && !address_allowed(&self.sites, &address) {
            return (
                Some(Ending::Failed(t("The tab left the run’s site.").into())),
                true,
            );
        }
        self.run.note_visit(tab.id, &address);
        let mut changed = self.receive_approval();
        let paused = self.paused.load(Ordering::Acquire);
        for _ in 0..32 {
            let event = match next_background_event(&self.run.events, &mut self.deferred, paused) {
                Ok(Some(event)) => event,
                Ok(None) => break,
                Err(_) => {
                    return (
                        Some(Ending::Failed(
                            t("Sid’s connection to the task closed.").into(),
                        )),
                        true,
                    );
                }
            };
            // A browser action that could leave the chosen site is refused before navigation.
            if let Event::Navigate(NavigationCommand::Load(destination), reply) = &event
                && !address_allowed(&self.sites, destination)
            {
                let _ = reply.send(Err(t("The tab left the run’s site.").into()));
                continue;
            }
            let Some(event) = self.run.dispatch(event, engine, tabs, false) else {
                continue;
            };
            changed = true;
            match event {
                Event::Told(Told::Progress(step)) | Event::Told(Told::Action(step)) => {
                    self.step = step
                }
                Event::Told(Told::Note { text, .. }) => self.step = text,
                Event::Told(Told::Question(question)) => {
                    if !self.questions.insert(question.id.clone()) {
                        continue;
                    }
                    if question.needs_decision() && !question.tool && self.approval.is_none() {
                        self.ask(
                            question.text,
                            address.clone(),
                            Decision::Question(question.id),
                        );
                    } else {
                        let _ = self.run.send(RunCommand::Skip { id: question.id });
                    }
                }
                Event::Told(Told::Paused(text)) | Event::Told(Told::Awaiting(text)) => {
                    if self.approval.is_none() {
                        return (Some(Ending::Failed(text)), true);
                    }
                    self.step = text;
                }
                Event::Finished(result) => {
                    let ending = match result {
                        Ok(answer) => Ending::Done(answer),
                        Err(error) if error == "Stopped." => Ending::Cancelled,
                        Err(error) => Ending::Failed(error),
                    };
                    return (Some(ending), true);
                }
                _ => {}
            }
        }
        (None, changed)
    }

    fn receive_approval(&mut self) -> bool {
        if self.approval.is_some() {
            return false;
        }
        let Ok(request) = self.asks.try_recv() else {
            return false;
        };
        self.ask(
            format!("{} · {}", t(request.ask.words()), request.detail),
            request.page,
            Decision::Browser(request.reply),
        );
        true
    }

    pub(super) fn ask(&mut self, text: String, address: String, decision: Decision) {
        self.next_approval += 1;
        self.approval = Some(Approval {
            id: self.next_approval,
            text,
            address,
            decision,
        });
    }
}

pub(super) fn elapsed(seconds: u64) -> String {
    format!("{:02}:{:02}", seconds / 60, seconds % 60)
}
