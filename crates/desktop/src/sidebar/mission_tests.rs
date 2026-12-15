//! The view-parity test of docs/agent-core.md (H1.3): what the person does in the panel and in the Full Agent
//! comes to the same effects on the same mission. The panel sends what its controls make (`answer_intent`,
//! `detail_intent`, the composer's words); the Full Agent sends its `LiveRequest`s (`live_intent`).

use agent_home::LiveRequest;
use sid_harness::{
    mission::{
        Change, DetailReply, Effects, Intent, KeptDetail, KeptFact, MissionHost, MissionSnapshot,
        MissionVault, intend,
    },
    run::Question,
};

use super::{answer_intent, detail_intent, live_intent};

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

/// A mission whose run asked `questions`, and then made `changes`.
fn mission(questions: Vec<Question>, changes: Vec<Change>) -> MissionSnapshot {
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
    for change in changes {
        host.record(&id, change);
    }
    host.snapshot(&id).expect("held").clone()
}

fn effects(mission: &MissionSnapshot, intent: Intent) -> Effects {
    intend(mission, intent, &mut SameVault)
}

/// The panel's intent and the Full Agent's request come to the same effects, and to some.
fn same(mission: &MissionSnapshot, panel: Intent, full: &LiveRequest) {
    let full = live_intent(full, mission.leg).expect("the Full Agent's request is an intent");
    let (panel, full) = (effects(mission, panel), effects(mission, full));
    assert_eq!(panel, full);
    assert_ne!(panel, Effects::default(), "the action does something");
}

fn plain(id: &str, text: &str) -> Question {
    Question {
        id: id.into(),
        text: text.into(),
        ..Question::default()
    }
}

#[test]
fn words_typed_with_no_question_open_steer_the_run_in_both_views() {
    let mission = mission(Vec::new(), Vec::new());
    same(
        &mission,
        Intent::Type {
            text: "By the window".into(),
        },
        &LiveRequest::Message("By the window".into()),
    );
}

#[test]
fn a_plain_question_answered_from_the_composer_is_the_same_answer_in_both_views() {
    // The panel's composer sends its words and the harness answers the first question with them; the Full Agent
    // answers its first question itself.
    let mission = mission(vec![plain("q1", "Which day?")], Vec::new());
    let full = LiveRequest::Answer {
        id: "q1".into(),
        text: "Friday".into(),
        allow: None,
    };
    same(
        &mission,
        Intent::Type {
            text: "Friday".into(),
        },
        &full,
    );
}

#[test]
fn a_decision_s_buttons_are_the_same_answer_in_both_views() {
    let decision = Question {
        vault: Some("card".into()),
        ..plain("q1", "May I type your card number?")
    };
    let mission = mission(vec![decision], Vec::new());
    let said = "Allow for this task".to_owned();
    let full = LiveRequest::Answer {
        id: "q1".into(),
        text: said.clone(),
        allow: Some(true),
    };
    same(
        &mission,
        answer_intent(mission.leg, "q1", said, Some(true)),
        &full,
    );
}

#[test]
fn a_detail_is_kept_and_told_the_same_in_both_views() {
    let detail = Question {
        about: "Mobile phone number".into(),
        ..plain("q1", "Your mobile number?")
    };
    let mission = mission(vec![detail], Vec::new());
    for private in [false, true] {
        let full = LiveRequest::Detail {
            message: 7,
            id: "q1".into(),
            about: "Mobile phone number".into(),
            question: "Your mobile number?".into(),
            text: "010".into(),
            private,
        };
        same(
            &mission,
            detail_intent(mission.leg, "q1", "010".into(), private),
            &full,
        );
        let skip = Intent::Skip {
            ask: sid_harness::mission::AskId {
                leg: mission.leg,
                id: "q1".into(),
            },
        };
        same(&mission, skip, &LiveRequest::Skip("q1".into()));
    }
}

#[test]
fn a_yes_or_no_continue_and_stop_are_the_same_in_both_views() {
    let waiting = vec![
        Change::Fact {
            question: "Is it for you?".into(),
        },
        Change::Handoff {
            message: String::new(),
        },
    ];
    let mission = mission(Vec::new(), waiting);
    let fact = |yes| Intent::Fact {
        question: "Is it for you?".into(),
        yes,
    };
    same(
        &mission,
        fact(true),
        &LiveRequest::Fact {
            question: "Is it for you?".into(),
            yes: true,
        },
    );
    same(&mission, Intent::Continue, &LiveRequest::Continue);
    same(&mission, Intent::Stop, &LiveRequest::Stop);
}

#[test]
fn a_new_mission_and_an_answer_kept_after_its_mission_are_no_intent_of_a_mission() {
    assert_eq!(
        live_intent(
            &LiveRequest::Start {
                goal: "Plan a trip".into()
            },
            1
        ),
        None
    );
    let keep = LiveRequest::Keep {
        title: "Shoe size".into(),
        text: "42".into(),
    };
    assert_eq!(live_intent(&keep, 1), None);
}

/// The person's hand on the run's tab (docs/full-agent-harness.md §11 W4b): the panel's Take over
/// and Give back and the Full Agent's are the same.
#[test]
fn take_over_and_give_back_are_the_same_in_both_views() {
    let working = mission(Vec::new(), Vec::new());
    same(&working, Intent::TakeOver, &LiveRequest::TakeOver);
    assert_eq!(effects(&working, Intent::TakeOver).taken, Some(true));
    let taken = mission(Vec::new(), vec![Change::TakenOver]);
    same(&taken, Intent::GiveBack, &LiveRequest::GiveBack);
    assert_eq!(effects(&taken, Intent::GiveBack).taken, Some(false));
}
