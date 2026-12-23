//! Full Agent drawn in a window with no screen, and used as the person uses it: missions go in as the harness keeps
//! them, and what the view asks of the window comes back. The test plays the window: it gives each intent to the
//! harness's own rule (`MissionHost::intend`), records what a run would say, and hands the missions in again, as
//! `crates/desktop` does (`sidebar/full_view.rs`). Nothing here decides for the agent, and neither does the view.

mod answers;
mod asks;
mod board;
mod crew;
mod drop;
mod files;
mod layout;
mod missions;
mod top_bar;

use std::{cell::RefCell, collections::HashMap, rc::Rc};

use gpui::{Bounds, Entity, Modifiers, Pixels, TestAppContext, VisualTestContext};
use sid_harness::mission::{
    Change, DetailReply, Effects, KeptDetail, KeptFact, MissionHost, MissionSnapshot, MissionVault,
};

use crate::{AgentHome, LiveMission, LiveRequest};

/// A vault that keeps what it is given, and says so.
struct Keeps;

impl MissionVault for Keeps {
    fn answer_detail(
        &mut self,
        about: &str,
        _question: &str,
        text: &str,
        private: bool,
    ) -> Result<Option<KeptDetail>, String> {
        let (said, reply) = if private {
            let reply = DetailReply::Private {
                key: "kept".into(),
                label: about.into(),
                value: text.into(),
            };
            (format!("{about}: given privately"), reply)
        } else {
            (text.to_owned(), DetailReply::Text { text: text.into() })
        };
        Ok(Some(KeptDetail {
            card: said.clone(),
            said,
            reply,
            follow_up: format!("{about}: {text}"),
        }))
    }

    fn answer_fact(&mut self, question: &str, yes: bool) -> KeptFact {
        KeptFact {
            saved: "Kept in your vault".into(),
            message: format!("{}: {question}", if yes { "Yes" } else { "No" }),
        }
    }

    fn keep_answer(&mut self, _title: &str, _text: &str) {}
}

/// A window with Full Agent in it, the missions of that window, and what the view asked of it.
struct Stage<'a> {
    cx: &'a mut VisualTestContext,
    home: Entity<AgentHome>,
    host: MissionHost,
    /// The window's missions, the newest first: the number the view knows each by, and its id in the host.
    missions: Vec<(u64, String)>,
    begun: u64,
    /// What the window counted of its missions' runs.
    count: Option<&'static str>,
    asked: Rc<RefCell<Vec<LiveRequest>>>,
}

impl<'a> Stage<'a> {
    fn open(app: &'a mut TestAppContext) -> Self {
        app.update(crate::install_keymap);
        let (home, cx) = app.add_window_view(|_, cx| AgentHome::new(cx));
        let asked: Rc<RefCell<Vec<LiveRequest>>> = Rc::default();
        cx.update(|_, cx| {
            let asked = asked.clone();
            cx.subscribe(&home, move |_, request: &LiveRequest, _| {
                asked.borrow_mut().push(request.clone());
            })
            .detach();
        });
        cx.run_until_parked();
        Self {
            cx,
            home,
            host: MissionHost::new(None),
            missions: Vec::new(),
            begun: 0,
            count: None,
            asked,
        }
    }

    fn id(&self, key: u64) -> String {
        let mission = self.missions.iter().find(|(known, _)| *known == key);
        mission.expect("a mission of the window").1.clone()
    }

    fn snapshot(&self, key: u64) -> &MissionSnapshot {
        self.host.snapshot(&self.id(key)).expect("held")
    }

    /// The window hands the view its missions as they are now.
    fn hand_in(&mut self) {
        let missions = self
            .missions
            .iter()
            .map(|(key, id)| LiveMission {
                key: *key,
                snapshot: self.host.snapshot(id).expect("held").clone(),
                preview: None,
                page: None,
                page_css: None,
                pointer: None,
                count: self.count.map(Into::into),
            })
            .collect();
        self.home.update(self.cx, |home, cx| {
            home.show_missions(missions, HashMap::new(), cx);
        });
        self.cx.run_until_parked();
    }

    /// A mission begun on `goal` as the window begins one, its run at work. The number the view knows it by.
    fn begin(&mut self, goal: &str) -> u64 {
        let id = self.host.open();
        self.host.record(&id, Change::Begun { goal: goal.into() });
        self.begun += 1;
        self.missions.insert(0, (self.begun, id));
        self.hand_in();
        self.begun
    }

    /// What the mission's run said or did, or what the window did to it.
    fn run_says(&mut self, key: u64, change: Change) {
        let id = self.id(key);
        self.host.record(&id, change);
        self.hand_in();
    }

    /// What the view asked of the window since the last look.
    fn asked(&mut self) -> Vec<LiveRequest> {
        self.asked.borrow_mut().drain(..).collect()
    }

    /// The window's part for the one thing the view just asked of a mission: the harness says what the intent
    /// means, its changes are recorded, and the view is handed the mission again. What the harness said.
    fn carry_out(&mut self) -> Effects {
        let asked = self.asked();
        let [LiveRequest::Tell { mission, intent, .. }] = asked.as_slice() else {
            panic!("the view asked {asked:?}, not one thing of one mission");
        };
        let id = self.id(*mission);
        let effects = self.host.intend(&id, intent.clone(), &mut Keeps);
        self.hand_in();
        effects.expect("held")
    }

    /// Where the element called `name` is drawn, when the last frame has it.
    fn at(&mut self, name: &str) -> Option<Bounds<Pixels>> {
        if !crate::named::has(name) {
            return None;
        }
        self.cx
            .debug_bounds(Box::leak(name.to_owned().into_boxed_str()))
    }

    fn shows(&mut self, name: &str) -> bool {
        self.at(name).is_some()
    }

    fn click(&mut self, name: &str) {
        let Some(bounds) = self.at(name) else {
            panic!("nothing on screen is called {name}");
        };
        self.cx.simulate_click(bounds.center(), Modifiers::none());
        self.cx.run_until_parked();
    }

    fn write(&mut self, words: &str) {
        let words = words.to_owned();
        self.home.update(self.cx, |home, cx| {
            home.prompt
                .update(cx, |prompt, cx| prompt.set_text(words, cx));
        });
        self.cx.run_until_parked();
    }

    /// Writes `words` in the composer and sends them with its button.
    fn send(&mut self, words: &str) {
        self.write(words);
        self.click("fa-send");
    }
}
