use super::*;

impl BrowserWindow {
    pub(in crate::window) fn stop_scheduled_on_close(&mut self, cx: &mut App) {
        for hosted in std::mem::take(&mut self.runs.scheduled) {
            let ending = (RunStatus::Stopped, t("Stopped by you.").to_owned());
            let tab = self.retire_scheduled(hosted, ending, cx);
            let _ = self.tabs.detach(tab);
        }
    }

    pub(super) fn retire_scheduled(
        &mut self,
        hosted: Hosted,
        ending: (RunStatus, String),
        cx: &mut App,
    ) -> TabId {
        let (status, summary) = ending;
        let Hosted {
            tab,
            run,
            record,
            steps,
            folder,
            waiting,
            ..
        } = hosted;
        let links = run.visited().to_vec();
        run.cleanup(&mut self.engine, &mut self.tabs);
        if let Some(profile) = self.profile_id {
            let ids: Vec<_> = waiting.iter().map(|decision| decision.id.clone()).collect();
            let _ = crate::app::schedules::take_decisions(cx, profile, &ids);
            let _ = crate::app::schedules::take_stop(cx, profile, &record);
        }
        // What waited for a yes gets a no, so that no thread keeps waiting.
        for waiting in waiting {
            if let Slot::Browser(reply) = waiting.slot {
                let _ = reply.send(false);
            }
        }
        self.engine.release_background(tab);
        if let Some(profile) = self.profile_id {
            crate::app::schedules::finished(
                cx, profile, &record, status, &summary, &steps, &links, &folder,
            );
        }
        tab
    }
}

pub(super) fn note(hosted: &mut Hosted, line: &str) {
    let line = line.trim();
    if !line.is_empty()
        && hosted.steps.last().is_none_or(|last| last != line)
        && hosted.steps.len() < 200
    {
        hosted.steps.push(line.to_owned());
    }
}
