//! The view-parity test of docs/agent-core.md (H1.3): what the person does in the panel and in the Full Agent
//! comes to the same effects on the same mission. The Full Agent's view sends the harness's intents itself, naming
//! a question by the id its snapshot gives (`agent_home::LiveRequest::Tell`); the panel's controls make theirs from
//! the run's count and the question's own id (`answer_intent`, `detail_intent`, the composer's words).

use sid_harness::{
    mission::{
        AskAnswer, AskId, Change, DetailReply, Effects, Intent, KeptDetail, KeptFact, MissionHost,
        MissionSnapshot, MissionVault, intend,
    },
    run::Question,
};

use super::{answer_intent, detail_intent};

/// A vault that says the same thing every time, and keeps nothing.
struct SameVault;

impl MissionVault for SameVault {
    fn answer_detail(
        &mut self,
        about: &str,
        _question: &str,
        text: &str,
        private: bool,
    ) -> Result<Option<KeptDetail>, String> {
        let reply = if private {
            DetailReply::Private {
                key: "k".into(),
                label: about.into(),
                value: text.into(),
            }
        } else {
            DetailReply::Text { text: text.into() }
        };
        Ok(Some(KeptDetail {
            card: "kept".into(),
            said: format!("{about}: {text}"),
            reply,
            follow_up: format!("{about}: {text}"),
        }))
    }

    fn answer_fact(&mut self, question: &str, yes: bool) -> KeptFact {
        KeptFact {
            saved: "kept".into(),
            message: format!("{yes}: {question}"),
        }
    }

    fn keep_answer(&mut self, _title: &str, _text: &str) {}
}

/// A mission whose run asked `questions`.
fn mission(questions: Vec<Question>) -> MissionSnapshot {
    let mut host = MissionHost::new(None);
    let id = host.open();
    host.record(
        &id,
        Change::Begun {
            goal: "Book a table for two".into(),
        },
    );
    for question in questions {
        host.record(&id, Change::Asked { question });
    }
    host.snapshot(&id).expect("held").clone()
}

fn effects(mission: &MissionSnapshot, intent: Intent) -> Effects {
    intend(mission, intent, &mut SameVault)
}

/// The question as the Full Agent's view names it: by the id in the mission's snapshot.
fn asked(mission: &MissionSnapshot, id: &str) -> AskId {
    let ask = mission.asks.iter().find(|ask| ask.id.id == id);
    ask.expect("the run asked it").id.clone()
}

/// The panel's intent and the Full Agent's are one, and it does something.
fn same(mission: &MissionSnapshot, panel: Intent, full: Intent) {
    assert_eq!(panel, full);
    assert_ne!(
        effects(mission, panel),
        Effects::default(),
        "the action does something"
    );
}

fn plain(id: &str, text: &str) -> Question {
    Question {
        id: id.into(),
        text: text.into(),
        ..Question::default()
    }
}

#[test]
fn a_plain_question_s_answer_is_the_same_picked_in_either_view_or_typed_in_the_composer() {
    let mission = mission(vec![plain("q1", "Which day?")]);
    let full = Intent::Answer {
        ask: asked(&mission, "q1"),
        answer: AskAnswer::Text {
            text: "Friday".into(),
        },
    };
    same(
        &mission,
        answer_intent(mission.leg, "q1", "Friday".into(), None),
        full.clone(),
    );
    // Both composers send their words, and the harness answers the run's first plain question with them.
    let typed = Intent::Type {
        text: "Friday".into(),
    };
    assert_eq!(effects(&mission, typed), effects(&mission, full));
}

#[test]
fn a_decision_s_buttons_are_the_same_answer_in_both_views() {
    let decision = Question {
        vault: Some("card".into()),
        ..plain("q1", "May I type your card number?")
    };
    let mission = mission(vec![decision]);
    let said = "Allow for this task".to_owned();
    let full = Intent::Answer {
        ask: asked(&mission, "q1"),
        answer: AskAnswer::Decision {
            allow: true,
            said: said.clone(),
        },
    };
    same(
        &mission,
        answer_intent(mission.leg, "q1", said, Some(true)),
        full,
    );
}

#[test]
fn a_detail_is_kept_and_told_the_same_in_both_views() {
    let detail = Question {
        about: "Mobile phone number".into(),
        ..plain("q1", "Your mobile number?")
    };
    let mission = mission(vec![detail]);
    for private in [false, true] {
        let full = Intent::Answer {
            ask: asked(&mission, "q1"),
            answer: AskAnswer::Detail {
                text: "010".into(),
                private,
            },
        };
        same(
            &mission,
            detail_intent(mission.leg, "q1", "010".into(), private),
            full,
        );
    }
}
