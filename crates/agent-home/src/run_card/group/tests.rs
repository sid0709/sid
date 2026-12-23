//! The grouping, on lists made up for it. Whatever the list, every entry of the record is on the screen in one place.

use sid_harness::milestones::State;

use super::*;

mod ends;

const GOAL: &str = "Find a desk lamp under $80";
const LOOK: Line<'_> = Line::Start("Looking at the current tab");
const ANSWER: Line<'_> = Line::Reply("The second lamp is the best of the three.");
const DONE: Line<'_> = ended(How::Done, &[]);

const fn ended<'a>(how: How, stages: &'a [Stage]) -> Line<'a> {
    Line::Ended {
        how,
        millis: 83_400,
        cost: 0.125,
        stages,
    }
}

const fn used<'a>(title: &'a str, failed: bool) -> Line<'a> {
    Line::Used {
        kind: ResourceKind::App,
        title,
        failed,
    }
}

const UNDERSTOOD: Line<'_> = Line::Understood {
    text: "Compare desk lamps under $80 and name the best",
    detail: "Starting at https://lamps.example/",
};

const WORKING: On<'_> = On {
    stages: &[],
    waits: false,
};

/// The blocks of the record, each of its entries being in one of them and in no other.
fn grouped<'a>(lines: &[Line<'a>], on: Option<On<'a>>) -> Vec<Block<'a>> {
    let blocks = blocks(lines, on);
    let mut places: Vec<usize> = Vec::new();
    for block in &blocks {
        match block {
            Block::Entry(at) => places.push(*at),
            Block::Run(card) => places.extend(&card.record),
            Block::Quiet { lines, .. } => places.extend(lines),
        }
    }
    places.sort_unstable();
    let every: Vec<usize> = (0..lines.len()).collect();
    assert_eq!(places, every, "{lines:?}");
    blocks
}

/// What the screen has, in words: an entry by its place, a run by what it is.
fn shape(blocks: &[Block<'_>]) -> Vec<String> {
    let name = |block: &Block<'_>| match block {
        Block::Entry(at) => at.to_string(),
        Block::Run(_) => "card".into(),
        Block::Quiet { on: true, .. } => "row".into(),
        Block::Quiet { on: false, .. } => "nothing".into(),
    };
    blocks.iter().map(name).collect()
}

/// The one card of the record.
fn card<'a>(lines: &[Line<'a>], on: Option<On<'a>>) -> RunCard<'a> {
    let mut cards = grouped(lines, on)
        .into_iter()
        .filter_map(|block| match block {
            Block::Run(card) => Some(card),
            _ => None,
        });
    let card = cards.next().expect("a card");
    assert!(cards.next().is_none(), "one card");
    card
}

fn steps<'a>(card: &RunCard<'a>) -> Vec<&'a str> {
    card.steps.iter().map(|step| step.text).collect()
}

fn chip<'a>(title: &'a str, failed: bool) -> Chip<'a> {
    Chip::Used {
        kind: ResourceKind::App,
        title,
        failed,
    }
}

const OVER: Option<(u64, f64)> = Some((83_400, 0.125));

#[test]
fn what_a_run_says_is_a_step_once_and_what_it_does_is_what_it_does_now() {
    let mut run = vec![
        Line::Person(GOAL),
        LOOK,
        UNDERSTOOD,
        Line::Said("Opening the list of lamps"),
        Line::Did("Opening a page"),
        Line::State("Waiting for the page to load"),
        Line::Said("Scrolling down to see the rest of the list"),
        Line::Did("Scrolling"),
        Line::Said("Scrolling down to see the rest of the list"),
        Line::Did("Scrolling"),
    ];
    let on = card(&run, Some(WORKING));
    assert_eq!(on.request, 0);
    assert_eq!(on.title, "Compare desk lamps under $80 and name the best");
    assert_eq!(on.detail, "Starting at https://lamps.example/");
    assert_eq!(
        steps(&on),
        [
            "Opening the list of lamps",
            "Scrolling down to see the rest of the list"
        ]
    );
    assert_eq!((on.now, on.end), (Some("Scrolling"), None));
    assert_eq!(shape(&grouped(&run, Some(WORKING))), ["0", "card"]);
    // It ends: its answer and the pages of it come after the card, and the time is on it.
    run.extend([ANSWER, Line::Other, DONE]);
    let over = card(&run, None);
    assert_eq!(steps(&over), steps(&on));
    assert_eq!(over.now, None);
    let how = Some(How::Done);
    assert_eq!(over.end, Some(End { how, took: OVER }));
    assert_eq!(shape(&grouped(&run, None)), ["0", "card", "10", "11"]);
}

#[test]
fn a_run_that_told_nothing_is_a_row_and_then_only_its_answer() {
    let mut run = vec![
        Line::Person("How tall is a door?"),
        Line::Start("Reading 2 tabs given as reference"),
        LOOK,
    ];
    let row = |run: &[Line<'static>]| match grouped(run, Some(WORKING)).remove(1) {
        Block::Quiet { on: true, now, .. } => now,
        block => panic!("{block:?}"),
    };
    assert_eq!(row(&run), Some("Looking at the current tab"));
    // Where it is, in the words of every run, is no work of its own.
    run.push(Line::State("Writing a reply"));
    assert_eq!(row(&run), Some("Writing a reply"));
    run.extend([Line::Reply("Two metres."), DONE]);
    assert_eq!(shape(&grouped(&run, None)), ["0", "nothing", "4", "5"]);
}

#[test]
fn a_run_that_waits_for_the_person_has_its_card_whatever_it_told() {
    let run = [Line::Person(GOAL), LOOK];
    let waits = On {
        waits: true,
        ..WORKING
    };
    assert_eq!(shape(&grouped(&run, Some(waits))), ["0", "card"]);
    let card = card(&run, Some(waits));
    assert_eq!(
        (card.now, card.steps.len()),
        (Some("Looking at the current tab"), 0)
    );
}

#[test]
fn a_run_that_did_not_say_what_it_understood_is_called_by_the_first_line_of_its_request() {
    let said = Line::Said("Opening the list of lamps");
    let asked = Line::Person("\n  Find a desk lamp \nunder $80, in brass");
    let run = card(&[asked, LOOK, said], Some(WORKING));
    assert_eq!((run.title, run.detail), ("Find a desk lamp", ""));
    // A note that something held it up is no title: it is where the run is.
    let held = Line::State("The model did not answer. Trying the next one");
    let run = card(&[Line::Person(GOAL), LOOK, said, held], Some(WORKING));
    assert_eq!(run.title, GOAL);
    assert_eq!(
        run.now,
        Some("The model did not answer. Trying the next one")
    );
}

#[test]
fn what_it_used_is_there_once_at_the_step_that_used_it_first() {
    let run = [
        Line::Person(GOAL),
        LOOK,
        // Before its first words: they go with those.
        used("Shopping", false),
        Line::Said("Opening the list of lamps"),
        used("Mail", false),
        used("Mail", true),
        Line::Said("Reading the first lamp"),
        used("Shopping", false),
        used("Notes", true),
        used("Notes", false),
    ];
    let card = card(&run, Some(WORKING));
    assert_eq!(
        card.steps,
        [
            Step {
                text: "Opening the list of lamps",
                chips: vec![chip("Shopping", false), chip("Mail", true)],
            },
            Step {
                text: "Reading the first lamp",
                chips: vec![chip("Notes", false)],
            },
        ]
    );
    // The same name of another kind is another thing.
    let memory = Line::Used {
        kind: ResourceKind::Memory,
        title: "Mail",
        failed: false,
    };
    let run = [Line::Person(GOAL), LOOK, used("Mail", false), memory];
    assert_eq!(
        super::tests::card(&run, Some(WORKING)).steps[0].chips.len(),
        2
    );
}

#[test]
fn what_the_person_says_meanwhile_is_under_the_step() {
    let mut run = vec![
        Line::Person(GOAL),
        LOOK,
        Line::Said("Opening the list of lamps"),
        // A question's card is drawn by itself, and its answer is said.
        Line::Other,
        Line::Person("Brass"),
        Line::Said("Reading the brass ones"),
        Line::Person("The small one, please"),
    ];
    let card = card(&run, Some(WORKING));
    assert_eq!(
        steps(&card),
        ["Opening the list of lamps", "Reading the brass ones"]
    );
    assert_eq!(card.steps[0].chips, [Chip::Said("Brass")]);
    assert_eq!(card.steps[1].chips, [Chip::Said("The small one, please")]);
    assert_eq!(shape(&grouped(&run, Some(WORKING))), ["0", "card", "3"]);
    // Sid answers it at once: the two are a conversation, not work.
    run.extend([ANSWER, DONE]);
    assert_eq!(shape(&grouped(&run, None)), ["0", "card", "3", "6", "7"]);
    // So is a piece of the page's code that the person asked for beside the run.
    let run = [
        Line::Person(GOAL),
        LOOK,
        Line::Said("Opening the list of lamps"),
        Line::Person("Page code"),
        Line::Reply("<main></main>"),
        Line::Said("Reading the first lamp"),
    ];
    assert_eq!(
        shape(&grouped(&run, Some(WORKING))),
        ["0", "card", "3", "4"]
    );
}

#[test]
fn why_a_run_stops_for_the_person_is_a_step_of_it() {
    let mut run = vec![
        Line::Person(GOAL),
        LOOK,
        Line::Said("Opening the list of lamps"),
        Line::Did("Opening a page"),
        Line::Reply("Sign in on the page."),
    ];
    let hand = On {
        waits: true,
        ..WORKING
    };
    let asked = card(&run, Some(hand));
    assert_eq!(
        steps(&asked),
        ["Opening the list of lamps", "Sign in on the page."]
    );
    assert_eq!(asked.now, None);
    // The person did, and the run goes on.
    run.extend([
        Line::Plain("You gave the tab back to Sid."),
        Line::Said("Reading the first lamp"),
        ANSWER,
        DONE,
    ]);
    let over = card(&run, None);
    assert_eq!(steps(&over).len(), 3);
    assert_eq!(shape(&grouped(&run, None)), ["0", "card", "7"]);
    // It ends on that: why it stopped is all the answer there is.
    let run = [
        Line::Person(GOAL),
        LOOK,
        Line::Said("Opening the list of lamps"),
        Line::Reply("Sign in on the page."),
        ended(How::Failed, &[]),
    ];
    assert_eq!(steps(&card(&run, None)), ["Opening the list of lamps"]);
    assert_eq!(shape(&grouped(&run, None)), ["0", "card", "3"]);
}

fn stage(title: &str, state: State) -> Stage {
    Stage {
        title: title.into(),
        state,
    }
}

#[test]
fn a_run_shows_the_stages_of_its_own_plan_and_a_run_without_one_shows_none() {
    let then = [
        stage("Find lamps", State::Now),
        stage("Compare them", State::Waiting),
    ];
    let last = [
        stage("Find lamps", State::Done),
        stage("Compare them", State::Done),
    ];
    let said = Line::Said("Opening the list of lamps");
    let mut run = vec![Line::Person(GOAL), LOOK, said];
    let on = On {
        stages: &then,
        waits: false,
    };
    assert_eq!(card(&run, Some(on)).stages, then);
    run.extend([ANSWER, ended(How::Done, &last)]);
    assert_eq!(card(&run, None).stages, last);
    // The run after it has none, while it is on and when it is over.
    run.extend([Line::Person("And a cheaper one?"), LOOK, said]);
    let stages = |run: &[Line<'_>], on: Option<On<'_>>| -> Vec<usize> {
        let of = |block: &Block<'_>| match block {
            Block::Run(card) => Some(card.stages.len()),
            _ => None,
        };
        grouped(run, on).iter().filter_map(of).collect()
    };
    assert_eq!(stages(&run, Some(WORKING)), [2, 0]);
    run.extend([ANSWER, DONE]);
    assert_eq!(stages(&run, None), [2, 0]);
}

#[test]
fn every_entry_is_in_one_place_whatever_the_record() {
    let stages = [stage("Find lamps", State::Now)];
    let kinds = [
        Line::Person(GOAL),
        Line::Person("Brass"),
        Line::Aside,
        LOOK,
        LOOK,
        Line::Said("Opening the list of lamps"),
        Line::Said("Reading the first lamp"),
        Line::Did("Scrolling"),
        Line::State("Writing a reply"),
        used("Mail", false),
        used("Mail", true),
        UNDERSTOOD,
        Line::Plain("Logs saved"),
        ANSWER,
        Line::Draft,
        Line::Other,
        DONE,
        ended(How::Stopped, &stages),
    ];
    // Made up by a small generator, the same at every run of the test.
    let mut seed = 0x2545_F491_u32;
    let mut next = |below: usize| {
        seed ^= seed << 13;
        seed ^= seed >> 17;
        seed ^= seed << 5;
        seed as usize % below
    };
    for _ in 0..20_000 {
        let length = next(24);
        let lines: Vec<_> = (0..length).map(|_| kinds[next(kinds.len())]).collect();
        let on = On {
            stages: &stages,
            waits: next(2) == 0,
        };
        for on in [None, Some(on)] {
            let blocks = grouped(&lines, on);
            // One run is on at most, and it is the last there is.
            let live = |block: &Block<'_>| match block {
                Block::Run(card) => card.end.is_none(),
                Block::Quiet { on, .. } => *on,
                Block::Entry(_) => false,
            };
            let lives = blocks.iter().filter(|block| live(block)).count();
            assert!(lives <= usize::from(on.is_some()), "{lines:?}");
            // What is by itself keeps the order of the record.
            let alone: Vec<_> = blocks
                .iter()
                .filter_map(|block| match block {
                    Block::Entry(at) => Some(*at),
                    _ => None,
                })
                .collect();
            assert!(alone.is_sorted(), "{lines:?}");
        }
    }
}

#[test]
fn a_long_run_is_one_card_and_is_grouped_in_no_time() {
    let mut run = vec![Line::Person(GOAL), LOOK, UNDERSTOOD];
    let words: Vec<String> = (0..500).map(|at| format!("Reading lamp {at}")).collect();
    for word in &words {
        run.extend([
            Line::Said(word),
            Line::Did("Scrolling"),
            used("Mail", false),
            used(word, true),
        ]);
    }
    let began = std::time::Instant::now();
    let on = card(&run, Some(WORKING));
    assert_eq!(on.steps.len(), 500);
    assert_eq!(on.record.len(), run.len() - 1);
    // Far more than it takes, and far less than what the person would feel in a build that is not made for speed.
    assert!(began.elapsed().as_millis() < 200, "{:?}", began.elapsed());
}
