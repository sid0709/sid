//! What Sid asks, answered on its card: each answer is the harness's intent for that question.

use gpui::TestAppContext;
use sid_harness::{
    learn::Proposal,
    mission::{AskAnswer, AskId, AskState, Change, Intent, OfferId, Refusal},
    run::{Choice, Question},
};

use super::Stage;
use crate::LiveRequest;

fn question(id: &str, text: &str) -> Question {
    Question {
        id: id.into(),
        text: text.into(),
        ..Question::default()
    }
}

fn asked(question: Question) -> Change {
    Change::Asked { question }
}

fn ask(id: &str) -> AskId {
    AskId {
        leg: 1,
        id: id.into(),
    }
}

fn answer(mission: u64, id: &str, answer: AskAnswer) -> Vec<LiveRequest> {
    let intent = Intent::Answer {
        ask: ask(id),
        answer,
    };
    vec![LiveRequest::Tell {
        mission,
        intent,
        files: Vec::new(),
    }]
}

fn choice(label: &str, recommended: bool) -> Choice {
    Choice {
        label: label.into(),
        detail: String::new(),
        recommended,
    }
}

#[test]
fn a_question_with_answers_is_answered_by_one_of_them_or_in_the_person_s_own_words() {
    let mut app = TestAppContext::single();
    let mut stage = Stage::open(&mut app);
    let key = stage.begin("Book a table for two");
    let options = vec![choice("Friday", false), choice("Saturday", true)];
    let which = Question {
        options: options.clone(),
        ..question("q1", "Which day?")
    };
    stage.run_says(key, asked(which));
    // The recommended answer comes first.
    stage.click("fa-ask-1-1-q1-choice-0");
    let saturday = AskAnswer::Text {
        text: "Saturday".into(),
    };
    assert_eq!(stage.asked.borrow().as_slice(), answer(key, "q1", saturday));
    stage.carry_out();
    assert!(matches!(
        stage.snapshot(key).asks[0].state,
        AskState::Answered { .. }
    ));
    assert!(!stage.shows("fa-ask-1-1-q1-choice-0"));

    // The row for the person's own words sends the composer's next words to that question.
    let time = Question {
        options,
        ..question("q2", "Lunch or dinner?")
    };
    stage.run_says(key, asked(time));
    stage.click("fa-ask-1-1-q2-other");
    stage.send("Dinner, late");
    let own = AskAnswer::Text {
        text: "Dinner, late".into(),
    };
    assert_eq!(stage.asked.borrow().as_slice(), answer(key, "q2", own));
    stage.carry_out();
    // With no card waiting for them, the composer's words steer the run again.
    stage.send("A quiet table");
    let steer = Intent::Type {
        text: "A quiet table".into(),
    };
    let told = vec![LiveRequest::Tell {
        mission: key,
        intent: steer,
        files: Vec::new(),
    }];
    assert_eq!(stage.asked(), told);
}

#[test]
fn an_answer_that_is_picked_goes_letter_for_letter_whatever_its_card_shows() {
    let mut app = TestAppContext::single();
    let mut stage = Stage::open(&mut app);
    let key = stage.begin("Book a table for two");
    let labels = ["Thu 10:00 — “late”", " Fri  8:00 ", "금요일 저녁, 창가"];
    for (at, label) in labels.into_iter().enumerate() {
        let id = format!("q{}", at + 1);
        let options = labels.map(|label| Choice {
            detail: "By the window".into(),
            ..choice(label, false)
        });
        let which = Question {
            options: options.into(),
            why: "Two tables are left".into(),
            ..question(&id, "Which table?")
        };
        stage.run_says(key, asked(which));
        stage.click(&format!("fa-ask-1-1-{id}-choice-{at}"));
        let picked = AskAnswer::Text { text: label.into() };
        assert_eq!(stage.asked.borrow().as_slice(), answer(key, &id, picked));
        stage.carry_out();
    }
}

#[test]
fn leave_is_given_or_refused_by_its_buttons_and_never_by_typed_words() {
    let mut app = TestAppContext::single();
    let mut stage = Stage::open(&mut app);
    let key = stage.begin("Pay the electricity bill");
    let card = Question {
        vault: Some("card".into()),
        ..question("q1", "May I type your card number?")
    };
    stage.run_says(key, asked(card));
    assert!(stage.shows("fa-allow-1-q1") && stage.shows("fa-deny-1-q1"));
    // Words in the composer do not decide: the harness refuses them, for the window to say why.
    stage.send("yes go ahead");
    assert_eq!(stage.carry_out().refused, Some(Refusal::UseDecision));
    stage.click("fa-allow-1-q1");
    let allow = AskAnswer::Decision {
        allow: true,
        said: "Allow for this task".into(),
    };
    assert_eq!(stage.asked.borrow().as_slice(), answer(key, "q1", allow));
    stage.carry_out();
    assert!(!stage.shows("fa-allow-1-q1"));

    // A connected tool's call is allowed once, or not.
    let call = Question {
        tool: true,
        ..question("q2", "Send the receipt by Gmail?")
    };
    stage.run_says(key, asked(call));
    stage.click("fa-deny-1-q2");
    let deny = AskAnswer::Decision {
        allow: false,
        said: "Don’t allow".into(),
    };
    assert_eq!(stage.asked.borrow().as_slice(), answer(key, "q2", deny));
    stage.carry_out();
    assert!(!stage.shows("fa-deny-1-q2"));
}

#[test]
fn a_detail_is_answered_in_its_own_field_kept_private_when_the_person_says_so_or_skipped() {
    let mut app = TestAppContext::single();
    let mut stage = Stage::open(&mut app);
    let key = stage.begin("Fill in the visa form");
    let phone = Question {
        about: "Mobile phone number".into(),
        ..question("q1", "Your mobile number?")
    };
    stage.run_says(key, asked(phone));
    assert!(stage.shows("fa-detail-1") && stage.shows("fa-skip-1") && stage.shows("fa-private-1"));
    // An empty field answers nothing.
    stage.click("fa-detail-1");
    assert_eq!(stage.asked(), []);
    let write = |stage: &mut Stage<'_>, words: &'static str| {
        stage.home.update(stage.cx, |home, cx| {
            home.detail
                .update(cx, |field, cx| field.set_text(words, cx));
        });
    };
    write(&mut stage, "010-1234-5678");
    stage.click("fa-detail-1");
    let open = AskAnswer::Detail {
        text: "010-1234-5678".into(),
        private: false,
    };
    assert_eq!(stage.asked.borrow().as_slice(), answer(key, "q1", open));
    stage.carry_out();
    assert!(!stage.shows("fa-detail-1"));

    // A private detail starts out kept private; Return in its field answers it.
    let passport = Question {
        about: "Passport number".into(),
        private: true,
        ..question("q2", "Your passport number?")
    };
    stage.run_says(key, asked(passport));
    write(&mut stage, "M1234567");
    stage.home.clone().update_in(stage.cx, |home, window, cx| {
        use gpui::Focusable as _;
        window.focus(&home.detail.read(cx).focus_handle(cx));
    });
    stage.cx.simulate_keystrokes("enter");
    let private = AskAnswer::Detail {
        text: "M1234567".into(),
        private: true,
    };
    assert_eq!(stage.asked.borrow().as_slice(), answer(key, "q2", private));
    stage.carry_out();

    // The person may keep a plain detail private too, or leave the question.
    let address = Question {
        about: "Home address".into(),
        ..question("q3", "Your home address?")
    };
    stage.run_says(key, asked(address));
    stage.click("fa-private-1");
    write(&mut stage, "12 Mapo-daero");
    stage.click("fa-detail-1");
    let kept = AskAnswer::Detail {
        text: "12 Mapo-daero".into(),
        private: true,
    };
    assert_eq!(stage.asked.borrow().as_slice(), answer(key, "q3", kept));
    stage.carry_out();
    let birthday = Question {
        about: "Date of birth".into(),
        ..question("q4", "Your date of birth?")
    };
    stage.run_says(key, asked(birthday));
    stage.click("fa-skip-1");
    let skip = Intent::Skip { ask: ask("q4") };
    let told = vec![LiveRequest::Tell {
        mission: key,
        intent: skip,
        files: Vec::new(),
    }];
    assert_eq!(stage.asked.borrow().as_slice(), told);
    stage.carry_out();
    assert_eq!(stage.snapshot(key).asks[3].state, AskState::Skipped);
    assert!(!stage.shows("fa-skip-1"));
}

#[test]
fn a_yes_or_no_and_an_answer_offered_to_keep_are_settled_on_their_cards() {
    let mut app = TestAppContext::single();
    let mut stage = Stage::open(&mut app);
    let key = stage.begin("Renew my library card");
    let fact = Change::Fact {
        question: "Are you a resident of Seoul?".into(),
    };
    stage.run_says(key, fact);
    let waits = Change::Handoff {
        message: String::new(),
    };
    stage.run_says(key, waits);
    stage.click("fa-yes-1");
    let yes = Intent::Fact {
        question: "Are you a resident of Seoul?".into(),
        yes: true,
    };
    let told = vec![LiveRequest::Tell {
        mission: key,
        intent: yes,
        files: Vec::new(),
    }];
    assert_eq!(stage.asked.borrow().as_slice(), told);
    assert_eq!(
        stage.carry_out().note.as_deref(),
        Some("Kept in your vault")
    );
    assert_eq!(stage.snapshot(key).facts[0].answered, Some(true));
    assert!(!stage.shows("fa-yes-1"));

    let proposal = Proposal {
        id: "p1".into(),
        kind: "answer".into(),
        title: "Library card number".into(),
        text: "2026-0412".into(),
    };
    let offered = Change::Offered {
        proposals: vec![proposal],
    };
    stage.run_says(key, offered);
    assert!(stage.shows("fa-keep-1-p1") && stage.shows("fa-pass-1-p1"));
    stage.click("fa-keep-1-p1");
    let offer = OfferId {
        leg: 1,
        id: "p1".into(),
    };
    let keep = Intent::Keep { offer, keep: true };
    let told = vec![LiveRequest::Tell {
        mission: key,
        intent: keep,
        files: Vec::new(),
    }];
    assert_eq!(stage.asked.borrow().as_slice(), told);
    stage.carry_out();
    assert!(!stage.shows("fa-keep-1-p1"));
}
