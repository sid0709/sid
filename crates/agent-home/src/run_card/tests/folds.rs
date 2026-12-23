//! What of the card is folded, and what a press on a fold shows.

use super::*;

fn long(steps: usize) -> Vec<Line<'static>> {
    let mut lines = vec![GOAL, LOOK, UNDERSTOOD];
    for at in 0..steps {
        let words: &'static str = Box::leak(format!("Reading lamp {at}").into_boxed_str());
        lines.extend([Line::Said(words), Line::Did("Scrolling")]);
    }
    lines
}

const AT_WORK: Option<(Stands, bool, bool)> = Some((Stands::Working, true, false));

fn entries(asked: Vec<String>) -> Vec<String> {
    let entries = asked.into_iter().filter(|words| words.starts_with("entry"));
    entries.collect()
}

#[test]
fn a_run_at_work_shows_its_last_steps_and_the_ones_before_them_at_a_press() {
    let mut app = TestAppContext::single();
    let mut shown = Shown::new(&mut app, &long(4), AT_WORK);
    assert_eq!((shown.steps(), shown.at("-more-steps")), (4, None));
    shown.change(|panel| panel.lines = long(80));
    assert_eq!(shown.steps(), 4);
    assert!(shown.says(Says::EarlierSteps(76)));
    let title = "Compare desk lamps under $80 and name the best";
    let last = [
        "Reading lamp 76",
        "Reading lamp 77",
        "Reading lamp 78",
        "Reading lamp 79",
    ];
    assert_eq!(shown.asked()[0], title);
    assert_eq!(shown.asked()[1..5], last);
    // Fifty more, then the rest. Open, the card says under its title what the run understood.
    shown.press("-more-steps");
    assert_eq!(shown.steps(), 54);
    assert!(shown.says(Says::EarlierSteps(26)));
    let understood = [
        "Starting at https://lamps.example/",
        "Done when the best is named",
    ];
    assert_eq!(shown.asked()[1..3], understood);
    assert_eq!(shown.asked()[3], "Reading lamp 26");
    shown.press("-more-steps");
    assert_eq!((shown.steps(), shown.at("-more-steps")), (80, None));
    // Folded, it is as it was.
    shown.press("-steps");
    assert_eq!((shown.steps(), shown.at("-steps")), (4, None));
}

/// How long it has gone and what it has cost so far stand where what it took will.
#[test]
fn a_run_at_work_has_its_count_over_its_buttons_whatever_is_open() {
    let mut app = TestAppContext::single();
    let mut shown = Shown::new(&mut app, &at_work(), AT_WORK);
    for open in [Open::Folded, Open::Steps(0), Open::Record(0)] {
        shown.change(|panel| panel.open = open);
        let count = shown.at("-took").expect("the count is there");
        let stop = shown.at("-Stop").expect("the run can be stopped");
        assert!(count.bottom() <= stop.top(), "{open:?}");
        let above = match open {
            Open::Record(_) => shown.at("-lines"),
            Open::Folded | Open::Steps(_) => shown.at("-step-1"),
        };
        assert!(above.unwrap().bottom() <= count.top(), "{open:?}");
    }
}

#[test]
fn a_run_that_is_over_is_folded_to_its_title_and_its_time() {
    let mut app = TestAppContext::single();
    let mut shown = Shown::new(&mut app, &over(How::Done), None);
    assert_eq!(
        shown.asked(),
        ["Compare desk lamps under $80 and name the best"]
    );
    assert!(shown.at("-took").is_some());
    assert!(shown.says(Says::ShowSteps(2)));
    assert_eq!(shown.at("-record"), None);
    // Its steps come first, and then its record in their place, which ends with the time.
    shown.press("-steps");
    let steps = ["Opening the list of lamps", "Reading the first lamp"];
    assert_eq!(shown.asked()[3..], steps);
    assert_eq!(shown.steps(), 2);
    assert!(shown.says(Says::HideSteps) && shown.says(Says::ShowRecord));
    assert!(shown.at("-took").is_some());
    shown.press("-record");
    let lines = [1, 2, 3, 4, 5, 6, 8].map(|at| format!("entry {at}"));
    assert_eq!(shown.asked()[3..], lines);
    assert_eq!((shown.steps(), shown.at("-took")), (0, None));
    assert!(shown.says(Says::ShowSteps(2)) && shown.says(Says::HideRecord));
    // From the record back to the steps, and from either to the folded card.
    shown.press("-steps");
    assert_eq!((shown.steps(), shown.at("-lines")), (2, None));
    shown.press("-record");
    shown.press("-record");
    assert_eq!((shown.steps(), shown.at("-lines")), (0, None));
    assert_eq!(shown.asked().len(), 1);
}

#[test]
fn a_run_without_steps_offers_its_record_at_once() {
    let mut app = TestAppContext::single();
    let old = [
        GOAL,
        LOOK,
        UNDERSTOOD,
        Line::Plain("Opening a page"),
        ANSWER,
        ended(How::Done),
    ];
    let mut shown = Shown::new(&mut app, &old, None);
    assert_eq!((shown.steps(), shown.at("-steps")), (0, None));
    shown.press("-record");
    let lines = [1, 2, 3, 5].map(|at| format!("entry {at}"));
    assert_eq!(entries(shown.asked()), lines);
}

#[test]
fn a_run_with_a_plan_folds_its_stages_once_it_is_over() {
    use State::{Done, Now, Waiting};
    let mut lines = over(How::Failed);
    lines.pop();
    lines.push(Line::Ended {
        how: How::Failed,
        millis: 83_400,
        cost: 0.,
        stages: plan([Done, Now, Waiting]),
    });
    let mut app = TestAppContext::single();
    let mut shown = Shown::new(&mut app, &lines, None);
    assert!(shown.says(Says::ShowSteps(3)));
    assert_eq!(shown.steps(), 0);
    shown.press("-steps");
    let stages = ["Find lamps", "Compare them", "Name the best"];
    assert_eq!(shown.asked()[3..], stages);
}

/// What is drawn while a run works does not grow with the run: the window's thread draws it at everything the run tells.
#[test]
fn a_record_of_two_thousand_entries_is_no_more_on_the_screen_than_one_of_twenty() {
    let mut app = TestAppContext::single();
    let mut shown = Shown::new(&mut app, &long(8), AT_WORK);
    let few = (shown.asked().len(), shown.steps());
    shown.change(|panel| panel.lines = long(1_000));
    assert_eq!((shown.asked().len(), shown.steps()), few);
    // Its record is shown fifty lines at a time, the last ones first.
    shown.press("-record");
    let page = entries(shown.asked());
    assert_eq!(page.len(), 50);
    assert_eq!(page.last().unwrap(), "entry 2002");
    assert!(shown.says(Says::EarlierLines(1_952)));
    shown.press("-more-lines");
    let page = entries(shown.asked());
    assert_eq!((page.len(), page[0].as_str()), (100, "entry 1903"));
    // Over and folded, it is a title and its time.
    shown.change(|panel| {
        panel.on = None;
        panel.open = Open::default();
        panel.lines.extend([ANSWER, ended(How::Done)]);
    });
    assert_eq!(shown.asked().len(), 1);
    // And its steps are shown fifty at a time, the last ones first.
    shown.press("-steps");
    assert_eq!(shown.steps(), 50);
    assert!(shown.says(Says::EarlierSteps(950)));
}

/// Who reads what they opened does not have it move under their eyes as the run goes on, nor closed when it ends.
#[test]
fn what_is_open_begins_at_the_same_place_while_the_run_goes_on() {
    let mut app = TestAppContext::single();
    let mut shown = Shown::new(&mut app, &long(60), AT_WORK);
    let over = |panel: &mut Panel| {
        panel.on = None;
        panel.lines.extend([ANSWER, ended(How::Done)]);
    };
    shown.press("-more-steps");
    for steps in [60, 90] {
        shown.change(|panel| panel.lines = long(steps));
        assert_eq!(shown.asked()[3], "Reading lamp 6");
        assert_eq!(shown.steps(), steps - 6);
    }
    shown.change(over);
    assert_eq!(
        (shown.asked()[3].as_str(), shown.steps()),
        ("Reading lamp 6", 84)
    );
    // Under the title there is nothing but the record, which grows at its end.
    shown.change(|panel| {
        panel.on = AT_WORK;
        panel.lines = long(60);
    });
    shown.press("-record");
    for steps in [60, 90] {
        shown.change(|panel| panel.lines = long(steps));
        assert_eq!((shown.asked()[3].as_str(), shown.steps()), ("entry 73", 0));
        assert_eq!(shown.asked().len(), 3 + 2 + 2 * steps - 72);
    }
    shown.change(over);
    assert_eq!((shown.asked()[3].as_str(), shown.steps()), ("entry 73", 0));
    // At work the last steps are back once the record is folded.
    shown.change(|panel| {
        panel.on = AT_WORK;
        panel.lines = long(60);
    });
    shown.press("-record");
    assert_eq!((shown.steps(), shown.at("-lines")), (4, None));
}
