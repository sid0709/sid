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
    assert_eq!((shown.steps(), shown.at("-MoreSteps")), (4, None));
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
    shown.press("-MoreSteps");
    assert_eq!(shown.steps(), 54);
    assert!(shown.says(Says::EarlierSteps(26)));
    let understood = [
        "Starting at https://lamps.example/",
        "Done when the best is named",
    ];
    assert_eq!(shown.asked()[1..3], understood);
    assert_eq!(shown.asked()[3], "Reading lamp 26");
    shown.press("-MoreSteps");
    assert_eq!((shown.steps(), shown.at("-MoreSteps")), (80, None));
    // Folded, it is as it was.
    shown.press("-Steps");
    assert_eq!((shown.steps(), shown.at("-Steps")), (4, None));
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
    assert_eq!(shown.at("-Record"), None);
    // Its steps come first, then its record, which ends with the time.
    shown.press("-Steps");
    assert_eq!(shown.steps(), 2);
    assert!(shown.says(Says::HideSteps) && shown.says(Says::ShowRecord));
    assert!(shown.at("-took").is_some());
    shown.press("-Record");
    let asked = shown.asked();
    assert_eq!(
        asked[3..5],
        ["Opening the list of lamps", "Reading the first lamp"]
    );
    let lines = [1, 2, 3, 4, 5, 6, 8].map(|at| format!("entry {at}"));
    assert_eq!(asked[5..], lines);
    assert_eq!(shown.at("-took"), None);
    let (steps, record) = (shown.at("-step-1").unwrap(), shown.at("-record").unwrap());
    assert!(record.top() > steps.bottom());
    shown.press("-Record");
    shown.press("-Steps");
    assert_eq!((shown.steps(), shown.at("-record")), (0, None));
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
    assert_eq!((shown.steps(), shown.at("-Steps")), (0, None));
    shown.press("-Record");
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
    shown.press("-Steps");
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
    shown.press("-Record");
    let page = entries(shown.asked());
    assert_eq!(page.len(), 50);
    assert_eq!(page.last().unwrap(), "entry 2002");
    assert!(shown.says(Says::EarlierLines(1_952)));
    shown.press("-MoreLines");
    let page = entries(shown.asked());
    assert_eq!((page.len(), page[0].as_str()), (100, "entry 1903"));
    // Over and folded, it is a title and its time.
    shown.change(|panel| {
        panel.on = None;
        panel.open = Open::default();
        panel.lines.extend([ANSWER, ended(How::Done)]);
    });
    assert_eq!(shown.asked().len(), 1);
}

#[test]
fn a_fold_turns_over_at_each_press() {
    let mut open = Open::default();
    assert!(!open.is_open());
    open.press(Fold::Steps);
    open.press(Fold::MoreSteps);
    assert_eq!((open.steps, open.lines), (100, 0));
    open.press(Fold::Record);
    open.press(Fold::Steps);
    assert_eq!((open.steps, open.lines), (0, 50));
    assert!(open.is_open());
    open.press(Fold::MoreLines);
    open.press(Fold::Record);
    assert_eq!(open, Open::default());
}
