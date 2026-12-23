//! What the agent is sent from the panel: the words of a permission's buttons, of an answer that is picked, of a detail
//! that is typed, and of the suggestions. All of it holds however the panel draws them (docs/agent-sidebar.md).

use sid_harness::{
    mission::{AskAnswer, AskId, Change, Intent},
    run::{Choice, Question},
};

use super::{in_a_panel, record};
use crate::{
    locale::testing::drawn_in,
    sidebar::{
        mission::answer_intent,
        sent::{permission_answers, suggestions},
        view::choice::card_choices,
    },
};

/// The first question of a chat's first run, answered with `answer`.
fn answered(answer: AskAnswer) -> Intent {
    Intent::Answer {
        ask: first(),
        answer,
    }
}

fn first() -> AskId {
    AskId {
        leg: 1,
        id: "q1".into(),
    }
}

fn choice(label: &str) -> Choice {
    Choice {
        label: label.into(),
        detail: "What it means".into(),
        recommended: false,
    }
}

#[test]
fn a_permission_is_answered_in_the_words_of_its_buttons() {
    let sent = |korean, tool| {
        let (answers, untold) = drawn_in(korean, || permission_answers(tool));
        assert!(untold.is_empty(), "no Korean for {untold:?}");
        answers.map(|(words, allow)| answer_intent(1, "q1", words.to_owned(), Some(allow)))
    };
    let said = |allow, said: &str| {
        answered(AskAnswer::Decision {
            allow,
            said: said.into(),
        })
    };
    assert_eq!(
        sent(false, false),
        [
            said(true, "Allow for this task"),
            said(false, "Don’t allow")
        ]
    );
    assert_eq!(
        sent(true, false),
        [said(true, "이번 작업에 허용"), said(false, "허용 안 함")]
    );
    // Leave for one call of a connected tool is for that call.
    assert_eq!(
        sent(false, true),
        [said(true, "Allow this call"), said(false, "Don’t allow")]
    );
    assert_eq!(
        sent(true, true),
        [said(true, "이번 호출 허용"), said(false, "허용 안 함")]
    );
}

#[test]
fn an_answer_that_is_picked_is_sent_letter_for_letter() {
    let labels = ["Thu 10:00 — “late”", " Fri  8:00 ", "금요일 저녁, 창가"];
    let sent: Vec<Intent> = card_choices(&labels.map(choice))
        .into_iter()
        .map(|choice| answer_intent(1, "q1", choice.label.to_string(), None))
        .collect();
    let said = labels.map(|label| answered(AskAnswer::Text { text: label.into() }));
    assert_eq!(sent, said);
}

#[test]
fn a_detail_is_sent_as_it_was_typed_with_whether_it_is_private() {
    let detail = |private| Question {
        id: "q1".into(),
        text: "Which number may the shop call?".into(),
        about: "Mobile phone number".into(),
        options: vec![choice("The one on the page")],
        private,
        ..Question::default()
    };
    for private in [false, true] {
        in_a_panel(|sidebar, cx| {
            sidebar.runs = 1;
            let field = sidebar.add_ask(detail(private), cx).expect("a new card");
            let card = sidebar.cards;
            assert!(
                sidebar.add_ask(detail(private), cx).is_none(),
                "a question has one card"
            );
            field.update(cx, |field, cx| field.set_text(" 010-0000-0000 (work)", cx));
            let said = |text: &str| {
                Some(answered(AskAnswer::Detail {
                    text: text.into(),
                    private,
                }))
            };
            assert_eq!(
                sidebar.ask_intent(card, None, cx),
                said(" 010-0000-0000 (work)")
            );
            // One of the answers the page offers goes as its own words, whatever is in the box.
            let offered = Some("The one on the page".to_owned());
            assert_eq!(
                sidebar.ask_intent(card, offered, cx),
                said("The one on the page")
            );
            // An answered card sends nothing more.
            let answer = Change::Answered {
                ask: first(),
                said: "Mobile phone number: given".into(),
                card: "Kept in your vault as Mobile phone number.".into(),
            };
            record(sidebar, answer, cx);
            assert_eq!(sidebar.ask_intent(card, None, cx), None);
        });
    }
}

#[test]
fn a_suggestion_puts_its_words_in_the_field_and_a_private_window_asks_no_history() {
    let ways = |korean, private| {
        let (ways, untold) = drawn_in(korean, || suggestions(private));
        assert!(untold.is_empty(), "no Korean for {untold:?}");
        ways.into_iter()
            .map(|way| (way.words, way.fills))
            .collect::<Vec<_>>()
    };
    let itself = |words| (words, words);
    let english = [
        itself("Find the best-reviewed option on this page and explain why."),
        itself("Fill in this form with placeholder details and stop before submitting."),
        itself("Summarize the key facts on this page."),
        (
            "Find a page you visited before: start with @history",
            "@history ",
        ),
    ];
    assert_eq!(ways(false, false), english);
    assert_eq!(ways(false, true), english[..3]);
    let korean = [
        itself("이 페이지에서 평가가 가장 좋은 옵션을 찾고 그 이유를 설명해 주세요."),
        itself("이 양식을 임의의 정보로 채우고, 제출하기 전에 멈춰 주세요."),
        itself("이 페이지의 핵심 내용을 요약해 주세요."),
        (
            "전에 방문한 페이지 찾기: @history로 시작하세요",
            "@history ",
        ),
    ];
    assert_eq!(ways(true, false), korean);
    assert_eq!(ways(true, true), korean[..3]);
}
