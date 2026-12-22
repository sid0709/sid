//! The panel's side of the card of a run: what the record makes of a run, how one that is on stands, what the card
//! says, and what stays open on it.

use agent_home::run_card::{Chip, End, Line, Says, Step};
use gpui::App;
use sid_harness::{
    milestones::State,
    mission::{AskId, Change, How},
    resource::{ResourceKind, ResourceStatus},
    run::Question,
};

use super::*;
use crate::{
    locale::{phrase, testing::drawn_in},
    sidebar::{
        agent::Told,
        conversations::Conversation,
        entry::tests::{begin, finished, hear, in_a_panel, plan, show, used},
        timer,
    },
};

fn note(cx: &mut App, sidebar: &mut Sidebar, text: &str, detail: &str) {
    let (text, detail) = (text.into(), detail.into());
    hear(sidebar, Told::Note { text, detail }, cx);
}

/// What the chat shows of its record, with a run on when `on` says how it stands.
fn shown(sidebar: &Sidebar, on: Option<Stands>) -> Vec<Block<'_>> {
    let on = on.map(|stands| On {
        stages: sidebar.timer.stages(),
        waits: stands != Stands::Working,
    });
    blocks(&lines::lines(&sidebar.transcript), on)
}

#[test]
fn what_a_run_told_is_one_card_between_its_request_and_its_answer() {
    in_a_panel(|sidebar, cx| {
        begin(sidebar, cx);
        note(
            cx,
            sidebar,
            "A blue desk lamp under $80",
            "Done when one is found",
        );
        let uses = |title, status| Told::Resources(vec![used(ResourceKind::Skill, title, status)]);
        hear(sidebar, uses("Shopping", ResourceStatus::Opened), cx);
        hear(sidebar, uses("Prices", ResourceStatus::Failed), cx);
        hear(sidebar, Told::Progress("Opening the list".into()), cx);
        hear(sidebar, Told::Action("Opening a page".into()), cx);
        let text = "Blue, please".into();
        show(sidebar, Change::Said { text }, cx);
        hear(sidebar, Told::Progress("Reading the second one".into()), cx);
        show(sidebar, finished("The second one."), cx);
        let [Block::Entry(0), Block::Run(run), Block::Entry(9)] = &shown(sidebar, None)[..] else {
            panic!("a request, a card and an answer");
        };
        assert_eq!(run.request, 0);
        assert_eq!(run.title, "A blue desk lamp under $80");
        assert_eq!(run.detail, "Done when one is found");
        let used = |title, failed| Chip::Used {
            kind: ResourceKind::Skill,
            title,
            failed,
        };
        assert_eq!(
            run.steps,
            [
                Step {
                    text: "Opening the list",
                    chips: vec![
                        used("Shopping", false),
                        used("Prices", true),
                        Chip::Said("Blue, please")
                    ],
                },
                Step {
                    text: "Reading the second one",
                    chips: vec![],
                },
            ]
        );
        // Every entry but the request and the answer is in the card's record.
        assert_eq!(run.record, [1, 2, 3, 4, 5, 6, 7, 8, 10]);
        assert!(matches!(
            run.end,
            Some(End {
                how: Some(How::Done),
                took: Some(_)
            })
        ));
    });
}

#[test]
fn a_run_that_the_person_stopped_says_so_once() {
    for told in [true, false] {
        in_a_panel(|sidebar, cx| {
            begin(sidebar, cx);
            if told {
                hear(sidebar, Told::Progress("Opening the list".into()), cx);
                let text = "Blue, please".into();
                show(sidebar, Change::Said { text }, cx);
            }
            // As `Sidebar::stop` leaves it.
            sidebar.append(Entry::Reply(t("Stopped.").into()));
            sidebar.end_task(timer::How::Stopped);
            let blocks = shown(sidebar, None);
            let stopped =
                |run: &RunCard<'_>| run.end.is_some_and(|end| end.how == Some(How::Stopped));
            if told {
                // What the person said last is a part of the run, not a question that this answers.
                assert!(matches!(
                    &blocks[..],
                    [Block::Entry(0), Block::Run(run)] if stopped(run) && run.record == [1, 2, 3, 4, 5]
                ));
            } else {
                // Its row says how long it was before the person stopped it.
                assert!(matches!(
                    blocks[..],
                    [
                        Block::Entry(0),
                        Block::Quiet { on: false, .. },
                        Block::Entry(3)
                    ]
                ));
            }
        });
    }
}

#[test]
fn a_run_that_told_nothing_yet_is_a_row_and_one_that_waits_a_card() {
    in_a_panel(|sidebar, cx| {
        begin(sidebar, cx);
        let first = "Looking at the current tab";
        assert_eq!(
            shown(sidebar, Some(Stands::Working)),
            [
                Block::Entry(0),
                Block::Quiet {
                    on: true,
                    now: Some(first),
                    lines: vec![1],
                }
            ]
        );
        let blocks = shown(sidebar, Some(Stands::Leave));
        assert!(matches!(&blocks[..], [_, Block::Run(run)] if run.now == Some(first)));
        // Its plan stands in place of its steps.
        let stages = plan(&[("Find lamps", State::Now), ("Compare them", State::Waiting)]);
        hear(sidebar, Told::Plan(stages), cx);
        hear(sidebar, Told::Progress("Opening the list".into()), cx);
        let blocks = shown(sidebar, Some(Stands::Working));
        assert!(
            matches!(&blocks[..], [_, Block::Run(run)] if run.stages.len() == 2 && run.end.is_none())
        );
    });
}

/// A run in the record of a chat that Sid kept before lines had a kind, with its screens in Korean or in English.
fn kept_before(korean: bool) -> Vec<Entry> {
    let line = |text: &str| Entry::Activity(text.into());
    let record = || {
        vec![
            Entry::User("Find a desk lamp under $80".into()),
            line(&phrase("Reading {} tabs given as reference", &[&2])),
            line(t("Looking at the current tab")),
            Entry::Note {
                text: t("Understood.").into(),
                detail: phrase("Starting at {}", &[&"https://lamps.example/"]),
            },
            line("Opening the list"),
            line(t("Waiting for the page to load")),
            Entry::Note {
                text: "The model is slow".into(),
                detail: "Asked again".into(),
            },
            Entry::Reply("The second one.".into()),
            Entry::Took {
                millis: 900,
                how: timer::How::Failed,
                cost: 0.5,
                stages: Vec::new(),
            },
        ]
    };
    drawn_in(korean, record).0
}

#[test]
fn a_chat_from_before_lines_had_a_kind_is_read_whatever_the_language() {
    for (kept, now) in [(false, false), (false, true), (true, false), (true, true)] {
        let record = kept_before(kept);
        let (lines, _) = drawn_in(now, || lines::lines(&record));
        assert!(
            matches!(
                lines[..],
                [
                    Line::Person("Find a desk lamp under $80"),
                    Line::Start(_),
                    Line::Start(_),
                    // It did not say what it understood, so the card is called by the request.
                    Line::Understood { text: "", detail },
                    Line::Plain("Opening the list"),
                    Line::State(_),
                    Line::State("The model is slow"),
                    Line::Reply("The second one."),
                    Line::Ended {
                        how: How::Failed,
                        millis: 900,
                        cost: 0.5,
                        stages: [],
                    },
                ] if detail.ends_with("https://lamps.example/")
            ),
            "{lines:?}"
        );
        assert!(matches!(
            &blocks(&lines, None)[..],
            [Block::Entry(0), Block::Run(run), Block::Entry(7)] if run.title == "Find a desk lamp under $80"
        ));
    }
}

#[test]
fn what_no_run_does_has_no_card() {
    in_a_panel(|sidebar, cx| {
        let line = |text: &str| Entry::Activity(text.into());
        sidebar.append(Entry::User("What does this word mean?".into()));
        sidebar.append(line("Reading your selection"));
        sidebar.append(Entry::Reply("A lamp for a desk.".into()));
        sidebar.append(Entry::User("Find one".into()));
        sidebar.append(Entry::NeedsKey {
            task: "Find one".into(),
        });
        let all: Vec<_> = (0..5).map(Block::Entry).collect();
        assert_eq!(shown(sidebar, None), all);
        // The run that begins after them is its own.
        begin(sidebar, cx);
        hear(sidebar, Told::Progress("Opening the list".into()), cx);
        let blocks = shown(sidebar, Some(Stands::Working));
        assert_eq!(blocks[..5], all);
        assert!(matches!(&blocks[5..], [Block::Entry(5), Block::Run(run)] if run.request == 5));
    });
}

/// Sid was closed in the middle of a run, and what the person asked next was for no run.
#[test]
fn what_no_run_does_is_no_part_of_a_run_that_was_cut_off() {
    let line = |text: &str| Entry::Activity(text.into());
    let said = |text: &str| Entry::User(text.into());
    let told = |text: &str| Entry::Reply(text.into());
    let needs_key = || Entry::NeedsKey {
        task: "Find one".into(),
    };
    for aside in [
        vec![line("Reading your selection"), told("A lamp for a desk.")],
        vec![needs_key(), said("Show the script"), told("Here it is.")],
    ] {
        in_a_panel(|sidebar, cx| {
            begin(sidebar, cx);
            hear(sidebar, Told::Progress("Opening the list".into()), cx);
            sidebar.append(said("What does this word mean?"));
            let after = aside.len();
            aside.into_iter().for_each(|entry| sidebar.append(entry));
            let blocks = shown(sidebar, None);
            assert!(matches!(
                &blocks[..2],
                [Block::Entry(0), Block::Run(run)]
                    if run.record == [1, 2] && run.end.unwrap().how == Some(How::Stopped)
            ));
            let rest: Vec<_> = (3..=3 + after).map(Block::Entry).collect();
            assert_eq!(blocks[2..], rest);
        });
    }
}

fn now(sidebar: &Sidebar) -> Stands {
    stands(sidebar.missions.snapshot(&sidebar.mission).unwrap())
}

fn ask(id: &str) -> Question {
    Question {
        id: id.into(),
        text: "Which of the two?".into(),
        ..Question::default()
    }
}

/// Leave to use a connected tool, a detail of the person's, and a value that they enter on the page.
fn leave(id: &str) -> Question {
    Question {
        tool: true,
        ..ask(id)
    }
}

fn detail(id: &str) -> Question {
    Question {
        about: "Mobile phone number".into(),
        ..ask(id)
    }
}

fn private(id: &str) -> Question {
    Question {
        private: true,
        ..ask(id)
    }
}

#[test]
fn a_run_stands_as_what_it_needs_of_the_person() {
    in_a_panel(|sidebar, cx| {
        let asked = |question| Change::Asked { question };
        let id = |id: &str| AskId {
            leg: 1,
            id: id.into(),
        };
        let answered = |ask: &str| Change::Answered {
            ask: id(ask),
            said: "The second".into(),
            card: "The second".into(),
        };
        let awaits = |ask: &str| Change::Awaiting { ask: id(ask) };
        let hands_over = || Change::Handoff {
            message: String::new(),
        };
        begin(sidebar, cx);
        for (change, stands) in [
            (asked(ask("q1")), Stands::Answer),
            // Leave comes before an answer: it is what holds the run up.
            (asked(leave("q2")), Stands::Leave),
            (answered("q2"), Stands::Answer),
            (awaits("q1"), Stands::Answer),
            (answered("q1"), Stands::Working),
            (hands_over(), Stands::Hand),
            (Change::Resumed, Stands::Working),
            (Change::TakenOver, Stands::Taken),
            (Change::GivenBack, Stands::Working),
            // A value for the page holds nothing up until the run has nothing else to do.
            (asked(private("q3")), Stands::Working),
            (awaits("q3"), Stands::Hand),
            (Change::Resumed, Stands::Working),
            (asked(detail("q4")), Stands::Answer),
            // The page needs the person, whatever else is open.
            (hands_over(), Stands::Hand),
            (Change::Resumed, Stands::Answer),
            // Nothing holds the run up for them while they have its tab themselves.
            (asked(leave("q5")), Stands::Leave),
            (Change::TakenOver, Stands::Taken),
            (Change::GivenBack, Stands::Leave),
        ] {
            let told = format!("{change:?}");
            show(sidebar, change, cx);
            assert_eq!(now(sidebar), stands, "after {told}");
        }
        show(sidebar, finished("The second one."), cx);
        // The question for a detail is still open, and is not the next run's.
        begin(sidebar, cx);
        assert_eq!(now(sidebar), Stands::Working);
    });
}

#[test]
fn the_card_says_all_in_the_language_of_the_screens() {
    let all = [
        (Says::Stands(Stands::Working), "Working", "작업 중"),
        (
            Says::Stands(Stands::Answer),
            "Needs your answer",
            "답변 필요",
        ),
        (
            Says::Stands(Stands::Leave),
            "Needs your permission",
            "허용 필요",
        ),
        (Says::Stands(Stands::Hand), "Your turn", "직접 할 차례"),
        (
            Says::Stands(Stands::Taken),
            "You have the tab",
            "직접 조작하는 중",
        ),
        (Says::Stands(Stands::Done), "Done", "완료됨"),
        (Says::Stands(Stands::Stopped), "Stopped", "중지됨"),
        (
            Says::Stands(Stands::Failed),
            "Couldn’t finish",
            "끝내지 못함",
        ),
        (Says::Stands(Stands::Over), "", ""),
        (
            Says::Stage(2, 3),
            "Working · step 2 of 3",
            "작업 중 · 2/3단계",
        ),
        (Says::Act(Act::TakeOver), "Take over", "직접 하기"),
        (
            Says::Act(Act::GiveBack),
            "Give back to Sid",
            "Sid에게 돌려주기",
        ),
        (Says::Act(Act::Continue), "Continue", "계속"),
        (Says::Act(Act::Stop), "Stop", "중지"),
        (Says::Act(Act::ShowTab), "Show its tab", "작업 중인 탭 보기"),
        (
            Says::Act(Act::Watch),
            "Watch in Full Agent",
            "풀 에이전트에서 보기",
        ),
        (Says::ShowSteps(1), "Show the step", "단계 보기"),
        (Says::ShowSteps(7), "Show all 7 steps", "단계 7개 모두 보기"),
        (Says::HideSteps, "Hide the steps", "단계 접기"),
        (Says::EarlierSteps(1), "1 earlier step", "이전 단계 1개"),
        (Says::EarlierSteps(4), "4 earlier steps", "이전 단계 4개"),
        (Says::ShowRecord, "Show the record", "전체 기록 보기"),
        (Says::HideRecord, "Hide the record", "전체 기록 접기"),
        (Says::EarlierLines(1), "1 earlier line", "이전 줄 1개"),
        (Says::EarlierLines(9), "9 earlier lines", "이전 줄 9개"),
        (Says::Failed("Prices"), "Prices · Failed", "Prices · 실패"),
        (
            Says::You("Blue, please"),
            "You said Blue, please",
            "내가 한 말: Blue, please",
        ),
    ];
    for korean in [false, true] {
        for (what, english, translated) in all {
            let (said, untold) = drawn_in(korean, || says::says(what));
            assert_eq!(said, if korean { translated } else { english });
            assert_eq!(untold, Vec::<&str>::new());
        }
    }
}

#[test]
fn what_is_open_on_a_card_goes_with_its_chat() {
    in_a_panel(|sidebar, cx| {
        begin(sidebar, cx);
        sidebar.open_run(0, Open::Record(3));
        sidebar.parked.push(Conversation::default());
        sidebar.swap_parked(0);
        assert!(sidebar.opened.is_empty());
        sidebar.swap_parked(0);
        assert_eq!(sidebar.opened.get(&0), Some(&Open::Record(3)));
        sidebar.new_chat();
        assert!(sidebar.opened.is_empty());
    });
}

/// The pieces of a task that are worked on side by side are a card of their own, right under the card of their run, and
/// no line of its record.
#[test]
fn the_pieces_of_a_run_stand_under_its_card() {
    in_a_panel(|sidebar, cx| {
        begin(sidebar, cx);
        let crew = sid_harness::mission::Crew::default();
        show(sidebar, Change::Crew { crew }, cx);
        hear(sidebar, Told::Progress("Reading the first".into()), cx);
        for on in [Some(Stands::Working), None] {
            let shown = shown(sidebar, on);
            let [Block::Entry(0), Block::Run(run), Block::Entry(2)] = &shown[..] else {
                panic!("a request, a card and the pieces");
            };
            assert_eq!(run.record, [1, 3]);
        }
    });
}
