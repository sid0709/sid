use super::*;

impl AgentHome {
    pub(crate) fn submit_or_focus(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let text = self.prompt.read(cx).text().trim().to_owned();
        if text.is_empty() {
            self.focus_prompt(window, cx);
            if self.live_running() {
                return;
            }
            self.set_sid(SidClip::Listen, "Yes?".into(), " · I’m listening".into());
            self.cue_sid(1600.0, SidClip::Idle, "Idle", " · ready when you are");
            return;
        }
        self.prompt.update(cx, |prompt, cx| prompt.set_text("", cx));
        self.handle_input(text, false, window, cx);
    }

    pub(crate) fn trigger_mic(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if !self.showing_demo() {
            self.focus_prompt(window, cx);
            self.push_sid(None, false, "Type your request in the prompt.".into(), None);
            return;
        }
        if self.busy && self.pending_question.is_none() {
            return;
        }
        self.listening = true;
        self.set_sid(SidClip::Listen, "Listening".into(), "…".into());
        let text = if self.chat_replies == 0 && self.missions.iter().all(|m| !m.foreground) {
            "Book dinner for 2 this Friday near Gangnam under $100".to_owned()
        } else {
            "Remind me to call Mom at 7".to_owned()
        };
        self.cues
            .push_back(Cue::At(self.now_ms() + 1800.0, CueKind::User(text)));
        window.request_animation_frame();
        cx.notify();
    }

    pub(crate) fn run_demo(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.busy {
            return;
        }
        self.handle_input(
            "Book dinner for 2 this Friday near Gangnam under $100".into(),
            true,
            window,
            cx,
        );
    }

    pub(crate) fn handle_input(
        &mut self,
        text: String,
        demo: bool,
        _window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let text = text.trim().to_owned();
        if text.is_empty() {
            return;
        }
        self.listening = false;
        if let Some(pending) = self.pending_question.as_ref() {
            let key = pending.key;
            let message_id = pending.message_id;
            self.finish_question(message_id, key, text);
            cx.notify();
            return;
        }
        if !demo && self.live.is_some() && (!self.busy || self.live_running()) {
            self.submit_live(text, cx);
            return;
        }
        if self.busy {
            self.push_user(text);
            self.push_sid(
                Some("Chat · no mission".into()),
                false,
                "One sec — finishing the current question first.".into(),
                None,
            );
            cx.notify();
            return;
        }
        self.push_user(text.clone());
        match logic::classify(&text) {
            Some(Classified::Chat) | None => {
                self.chat_replies += 1;
                let reply = logic::chat_reply(&text, self.prefs.humor, self.chat_replies);
                self.set_sid(SidClip::Think, "Thinking".into(), " · just a chat".into());
                let at = self.now_ms();
                self.cues
                    .push_back(Cue::At(at + 700.0, CueKind::Typing(true)));
                self.cues.push_back(Cue::At(
                    at + 1400.0,
                    CueKind::Sid {
                        tag: Some("Chat · no mission".into()),
                        order: false,
                        text: reply,
                        bold: None,
                    },
                ));
                self.cues
                    .push_back(Cue::At(at + 1400.0, CueKind::Typing(false)));
                self.cues.push_back(Cue::At(
                    at + 1600.0,
                    CueKind::SetSid(
                        if self.prefs.humor {
                            SidClip::Humor
                        } else {
                            SidClip::Idle
                        },
                        "Idle".into(),
                        " · ready when you are".into(),
                    ),
                ));
            }
            Some(Classified::Order(info)) => {
                self.busy = true;
                self.demo = demo;
                self.answers.clear();
                let plan = build_plan(info, self.friday_label.clone());
                self.plan = Some(plan);
                self.set_sid(
                    SidClip::Think,
                    "Analyzing".into(),
                    " · thinking it through".into(),
                );
                let at = self.now_ms();
                self.cues
                    .push_back(Cue::At(at + 400.0, CueKind::AnalyzeOpen));
                let rows = self.plan.as_ref().map(|plan| plan.rows.len()).unwrap_or(0);
                for index in 0..rows {
                    self.cues.push_back(Cue::At(
                        at + 900.0 + index as f64 * 650.0,
                        CueKind::AnalyzeRow(index),
                    ));
                }
                let after = at + 1000.0 + rows as f64 * 650.0;
                self.cues.push_back(Cue::At(after, CueKind::AnalyzeClose));
                self.cues.push_back(Cue::At(
                    after + 400.0,
                    CueKind::Sid {
                        tag: Some("Order · clarifying".into()),
                        order: true,
                        text: format!(
                            "Got it — {} A few quick questions so I get it right.",
                            self.plan
                                .as_ref()
                                .map(|plan| plan.ack.clone())
                                .unwrap_or_default()
                        ),
                        bold: None,
                    },
                ));
                self.cues.push_back(Cue::At(after + 800.0, CueKind::Ask));
            }
        }
        cx.notify();
    }

    pub(crate) fn answer_question(
        &mut self,
        message_id: usize,
        choice: String,
        _window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if self.answer_live(message_id, choice.clone(), cx) {
            return;
        }
        let Some(pending) = self.pending_question.as_ref() else {
            return;
        };
        if pending.message_id != message_id {
            return;
        }
        let key = pending.key;
        let message_id = pending.message_id;
        self.finish_question(message_id, key, choice);
        cx.notify();
    }

    pub(crate) fn hand_off_today(&mut self, id: &'static str, cx: &mut Context<Self>) {
        if self.live_running() {
            return;
        }
        let Some(index) = self.today_items.iter().position(|item| item.id == id) else {
            return;
        };
        if self.today_items[index].handed || self.today_items[index].mission.is_none() {
            return;
        }
        let spec = self.today_items[index].mission.clone().unwrap();
        let title = spec.title.clone();
        self.today_items[index].handed = true;
        let mission_id = self.spawn_mission(spec, false, false);
        self.pulse(
            PulseEndpoint::TodayItem(id),
            PulseEndpoint::Sid,
            false,
            900.0,
        );
        self.pulse(
            PulseEndpoint::Sid,
            PulseEndpoint::Mission(mission_id),
            false,
            900.0,
        );
        if !self.busy {
            self.set_sid(SidClip::Work, "Working".into(), format!(" · {title}"));
        }
        self.push_sid(Some("Sid".into()), false, format!("On it. {title}."), None);
        cx.notify();
    }
}
