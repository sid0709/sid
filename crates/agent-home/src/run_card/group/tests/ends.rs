//! Where a run ends and what comes of it: its answer, a run that was cut off, a chat from before, and what is no run.

use super::*;

#[test]
fn a_run_says_how_it_ended() {
    let end = |how: How| {
        let said = Line::Said("Opening the list of lamps");
        let run = [Line::Person(GOAL), LOOK, said, ANSWER, ended(how, &[])];
        card(&run, None).end.unwrap()
    };
    for how in [How::Done, How::Failed, How::Stopped] {
        assert_eq!(
            end(how),
            End {
                how: Some(how),
                took: OVER
            }
        );
    }
}

#[test]
fn an_answer_that_the_run_had_said_already_is_shown_as_the_answer() {
    let said = Line::Said("Opening the list of lamps");
    let none = Line::Said("No lamp was found");
    let run = [
        Line::Person(GOAL),
        LOOK,
        said,
        none,
        ended(How::Failed, &[]),
    ];
    assert_eq!(steps(&card(&run, None)), ["Opening the list of lamps"]);
    assert_eq!(shape(&grouped(&run, None)), ["0", "card", "3"]);
    // With nothing else told there is no card for it.
    let run = [Line::Person(GOAL), LOOK, none, ended(How::Failed, &[])];
    assert_eq!(shape(&grouped(&run, None)), ["0", "nothing", "2", "3"]);
    // A draft its page confirmed holds the answer, and a run that was stopped has none.
    for (between, how) in [(Line::Draft, How::Done), (Line::Other, How::Stopped)] {
        let run = [
            Line::Person(GOAL),
            LOOK,
            between,
            said,
            none,
            ended(how, &[]),
        ];
        assert_eq!(steps(&card(&run, None)).len(), 2);
        assert_eq!(shape(&grouped(&run, None)), ["0", "card", "2"]);
    }
}

#[test]
fn a_run_that_was_cut_off_shows_as_stopped_and_the_next_has_a_card_of_its_own() {
    let said = Line::Said("Opening the list of lamps");
    let run = [
        Line::Person(GOAL),
        LOOK,
        said,
        Line::Did("Opening a page"),
        // Sid was closed here.
        Line::Person("Again, please"),
        LOOK,
        said,
    ];
    let blocks = grouped(&run, Some(WORKING));
    assert_eq!(shape(&blocks), ["0", "card", "4", "card"]);
    let ends: Vec<_> = blocks
        .iter()
        .filter_map(|block| match block {
            Block::Run(card) => Some(card.end),
            _ => None,
        })
        .collect();
    let cut = End {
        how: Some(How::Stopped),
        took: None,
    };
    assert_eq!(ends, [Some(cut), None]);
    // Taken up again with nothing on, both were.
    let cards = grouped(&run, None);
    assert!(matches!(&cards[3], Block::Run(card) if card.end == Some(cut)));
    // What the window says in the chat after that is none of the run's.
    let run = [Line::Person(GOAL), LOOK, said, Line::Plain("Logs saved")];
    assert_eq!(shape(&grouped(&run, None)), ["0", "card", "3"]);
}

#[test]
fn a_chat_kept_before_lines_had_a_kind_has_its_title_and_its_record() {
    let run = [
        Line::Person(GOAL),
        LOOK,
        UNDERSTOOD,
        Line::Plain("Opening the list of lamps"),
        Line::Plain("Opening a page"),
        ANSWER,
        Line::Other,
        DONE,
    ];
    let old = card(&run, None);
    assert_eq!(old.title, "Compare desk lamps under $80 and name the best");
    assert_eq!((old.steps.len(), old.now), (0, None));
    assert_eq!(old.record, [1, 2, 3, 4, 7]);
    assert_eq!(shape(&grouped(&run, None)), ["0", "card", "5", "6"]);
    // Before its end was kept: how it ended is not known, and what was said in the chat later is none of it.
    let before = [&run[..7], &[Line::Plain("Logs saved")]].concat();
    let old = card(&before, None);
    let unknown = End {
        how: None,
        took: None,
    };
    assert_eq!(old.end, Some(unknown));
    assert_eq!(shape(&grouped(&before, None)), ["0", "card", "5", "6", "7"]);
}

#[test]
fn a_request_that_no_run_took_is_drawn_as_it_was() {
    let aside = [
        // It waits for a key.
        Line::Aside,
        Line::Other,
        // A question about words the person picked.
        Line::Aside,
        Line::Plain("Reading your selection"),
        ANSWER,
        Line::Other,
        DONE,
        // Said with no run on.
        Line::Person("Page code"),
        Line::Reply("<main></main>"),
        Line::Plain("This tab already has an agent task."),
    ];
    let alone: Vec<String> = (0..aside.len()).map(|at| at.to_string()).collect();
    assert_eq!(shape(&grouped(&aside, None)), alone);
    // A run that was cut off before it is not made longer by it.
    let said = Line::Said("Opening the list of lamps");
    let run = [&[Line::Person(GOAL), LOOK, said], &aside[..]].concat();
    assert_eq!(grouped(&run, None).len(), 2 + aside.len());
    assert_eq!(card(&run, None).record, [1, 2]);
    // Nothing of a run is on the screen while its request is not in the record.
    assert_eq!(shape(&grouped(&aside, Some(WORKING))), alone);
}
