//! The count of a task: when it runs, what it says, and what a task leaves in the chat of its time and its cost.

use gpui::App;
use sid_harness::{chat::Ending, milestones::State, thread::Via};

use super::*;
use crate::sidebar::{
    conversations::Conversation,
    entry::tests::{begin, in_a_panel, plan},
    spent::tests::keep,
};

/// A task at work in the panel: its run, which had cost so much at each of its steps, is kept in `runs`.
fn at_work(sidebar: &mut Sidebar, runs: &Path, run: &str, costs: &[f64], cx: &mut App) {
    begin(sidebar, cx);
    sidebar
        .chat
        .said(run, Via::Chat, "Find a desk lamp under $80");
    keep(&runs.join(run), costs);
}

/// The window polls when another second has gone by: whether the panel is to be drawn again.
fn a_second_on(sidebar: &mut Sidebar, runs: &Path) -> bool {
    sidebar
        .every_timer()
        .for_each(|(timer, _)| timer.drawn = u64::MAX);
    sidebar.tick(runs)
}

#[test]
fn what_a_run_has_cost_is_told_beside_its_time_while_it_is_on() {
    let runs = tempfile::tempdir().unwrap();
    let runs = runs.path();
    in_a_panel(|sidebar, cx| {
        assert_eq!(sidebar.count(), None);
        begin(sidebar, cx);
        // Before its first step there is its time alone.
        assert!(a_second_on(sidebar, runs));
        assert_eq!(sidebar.count().unwrap().money(), None);
        let goal = "Find a desk lamp under $80";
        sidebar.chat.said("r1", Via::Chat, goal);
        keep(&runs.join("r1"), &[0.0042]);
        assert!(a_second_on(sidebar, runs));
        assert_eq!(sidebar.count().unwrap().money().unwrap(), "$0.0042");
        keep(&runs.join("r1"), &[0.0042, 0.031, 0.1158]);
        assert!(a_second_on(sidebar, runs));
        assert_eq!(sidebar.count().unwrap().money().unwrap(), "$0.12");
        assert!(sidebar.pulse_detail().unwrap().ends_with(" · $0.12"));
        // With no second gone by, there is nothing to draw again.
        sidebar.timer.drawn = sidebar.count().unwrap().seconds;
        assert!(!sidebar.tick(runs) || sidebar.count().unwrap().seconds > 0);
    });
    let count = |cost| Count { seconds: 276, cost };
    assert_eq!(count(0.1158).words(), "4:36 · $0.12");
    assert_eq!(count(0.).words(), "4:36");
}

/// Nobody tells what a run cost that the person stopped: it ends before it could.
#[test]
fn a_run_that_was_stopped_leaves_what_its_last_step_had_come_to() {
    let runs = tempfile::tempdir().unwrap();
    let runs = runs.path();
    in_a_panel(|sidebar, cx| {
        at_work(sidebar, runs, "r1", &[0.02, 0.05], cx);
        a_second_on(sidebar, runs);
        // A step since then is counted as well.
        keep(&runs.join("r1"), &[0.02, 0.05, 0.07]);
        sidebar.end_task(How::Stopped);
        assert!(matches!(
            sidebar.transcript.last(),
            Some(Entry::Took { how: How::Stopped, cost, .. }) if *cost == 0.07
        ));
        // What the run still adds, before it sees that it was stopped, changes nothing that was said.
        keep(&runs.join("r1"), &[0.02, 0.05, 0.07, 0.08]);
        a_second_on(sidebar, runs);
        assert_eq!(sidebar.count(), None);
        assert_eq!(sidebar.count_of(sidebar.serial).unwrap().cost, 0.07);
        // The next one begins from nothing, whatever the one before it adds to the thread meanwhile.
        begin(sidebar, cx);
        sidebar.chat.ended(
            "r1",
            Ending {
                cost: 0.08,
                ..Ending::default()
            },
        );
        a_second_on(sidebar, runs);
        assert_eq!(sidebar.count().unwrap().cost, 0.);
        sidebar.chat.said("r2", Via::Chat, "In brass");
        keep(&runs.join("r2"), &[0.001]);
        a_second_on(sidebar, runs);
        assert_eq!(sidebar.count().unwrap().cost, 0.001);
        // The chat has cost what both have.
        assert!((sidebar.chat_cost() - 0.071).abs() < 1e-9);
    });
}

/// The end of a run counts what its steps do not: the calls that read the request, planned it and wrote the answer.
#[test]
fn a_run_that_ended_by_itself_leaves_what_it_says_it_cost() {
    let runs = tempfile::tempdir().unwrap();
    let runs = runs.path();
    in_a_panel(|sidebar, cx| {
        at_work(sidebar, runs, "r1", &[0.02, 0.05], cx);
        a_second_on(sidebar, runs);
        assert_eq!(sidebar.count().unwrap().cost, 0.05);
        sidebar.chat.ended(
            "r1",
            Ending {
                cost: 0.06,
                ..Ending::default()
            },
        );
        sidebar.end_task(How::Done);
        assert!(matches!(
            sidebar.transcript.last(),
            Some(Entry::Took { how: How::Done, cost, .. }) if *cost == 0.06
        ));
    });
}

#[test]
fn a_task_out_of_sight_is_counted_and_draws_nothing_again() {
    let runs = tempfile::tempdir().unwrap();
    let runs = runs.path();
    in_a_panel(|sidebar, cx| {
        at_work(sidebar, runs, "r1", &[0.02], cx);
        sidebar.parked.push(Conversation::default());
        sidebar.swap_parked(0);
        assert!(!a_second_on(sidebar, runs));
        assert_eq!(sidebar.count(), None);
        sidebar.swap_parked(0);
        assert_eq!(sidebar.count().unwrap().cost, 0.02);
    });
}

/// Full Agent shows the chats of the window by their numbers, whichever of them the panel shows.
#[test]
fn what_a_task_has_come_to_is_known_of_every_chat_and_once_it_is_over() {
    let runs = tempfile::tempdir().unwrap();
    let runs = runs.path();
    in_a_panel(|sidebar, cx| {
        let mut tabs = browser_core::Tabs::default();
        let (first, second) = (tabs.open("".into()), tabs.open("".into()));
        sidebar.follow_tab(first);
        let (here, nowhere) = (sidebar.serial, 7);
        let cost = |sidebar: &Sidebar| sidebar.count_of(here).map(|count| count.cost);
        assert_eq!(cost(sidebar), None, "no task yet");
        at_work(sidebar, runs, "r1", &[0.02], cx);
        a_second_on(sidebar, runs);
        assert_eq!(cost(sidebar), Some(0.02));
        assert_eq!(sidebar.count_of(nowhere), None);
        assert!(sidebar.follow_tab(second));
        assert_eq!(cost(sidebar), Some(0.02), "the chat waits out of sight");
        sidebar.swap_parked(0);
        sidebar.end_task(How::Stopped);
        assert_eq!((cost(sidebar), sidebar.count()), (Some(0.02), None));
    });
}

#[test]
fn a_task_costs_what_the_endings_of_its_own_runs_say() {
    let line = |run: &str, json: &str| {
        Line::from_json(&format!(
            r#"{{"v":1,"ts":"2026-12-21T10:00:00Z","run":"{run}",{json}}}"#
        ))
        .unwrap()
    };
    let lines = vec![
        line("r1", r#""t":"user","text":"first""#),
        line(
            "r1",
            r#""t":"agent","status":"done","text":"one","cost":0.5"#,
        ),
        line("r2", r#""t":"user","text":"second""#),
        line(
            "r2",
            r#""t":"agent","status":"done","text":"two","cost":0.0125"#,
        ),
    ];
    assert_eq!(run_cost(&lines, 2), 0.0125, "only the lines the task added");
    assert_eq!(run_cost(&lines, 0), 0.5125);
    assert_eq!(
        run_cost(&lines, 4),
        0.,
        "a task whose run wrote no ending cost nothing known"
    );
}

#[test]
fn a_count_runs_while_the_task_is_on_and_stops_with_it() {
    let mut timer = TaskTimer::default();
    assert!(!timer.running());
    assert_eq!(
        timer.elapsed(),
        None,
        "before any task there is nothing to count"
    );
    assert_eq!(timer.stop(), None);
    timer.start(0);
    assert!(timer.running());
    std::thread::sleep(Duration::from_millis(20));
    let on = timer.elapsed().expect("the count is on");
    assert!(on >= Duration::from_millis(20));
    let length = timer.stop().expect("a task that is on ends with a length");
    assert!(length >= on);
    assert!(!timer.running());
    // The count stands where the task ended, however long the panel is looked at after.
    std::thread::sleep(Duration::from_millis(20));
    assert_eq!(timer.elapsed(), Some(length));
    // And the task ends once.
    assert_eq!(timer.stop(), None);
    // The next task counts from nothing.
    timer.start(0);
    assert!(timer.elapsed().unwrap() < length + Duration::from_secs(1));
    assert!(timer.running());
}

#[test]
fn a_task_begins_without_a_plan_however_the_one_before_it_went() {
    let mut timer = TaskTimer::default();
    timer.start(0);
    timer.plan(&plan(&[("Find lamps", State::Now)]));
    assert_eq!(timer.stages().len(), 1);
    timer.start(0);
    assert!(timer.stages().is_empty());
}

#[test]
fn a_task_leaves_the_line_of_how_long_it_took_once() {
    let mut timer = TaskTimer::default();
    assert!(timer.took(How::Done, 0.).is_none(), "no task, no line");
    timer.start(0);
    std::thread::sleep(Duration::from_millis(15));
    let Some(Entry::Took { millis, how, .. }) = timer.took(How::Stopped, 0.) else {
        panic!("a task that is on leaves its length");
    };
    assert!((15..5_000).contains(&millis), "{millis} ms");
    assert_eq!(how, How::Stopped);
    // A task is ended by a finish, a stop, a failure; whichever comes second leaves nothing.
    assert!(timer.took(How::Failed, 0.).is_none());
}

#[test]
fn the_panel_is_drawn_again_only_when_the_second_changes() {
    let mut timer = TaskTimer::default();
    assert!(!timer.moved(), "nothing is counted");
    timer.start(0);
    assert!(!timer.moved(), "the first second has not come");
    // A count that was last drawn at an earlier second has moved on.
    timer.drawn = 41;
    assert!(timer.moved());
    assert!(!timer.moved(), "once drawn at that second, not again");
}

#[test]
fn a_stopwatch_reads_minutes_and_seconds_then_hours() {
    assert_eq!(face(0), "0:00");
    assert_eq!(face(9), "0:09");
    assert_eq!(face(42), "0:42");
    assert_eq!(face(83), "1:23");
    assert_eq!(face(725), "12:05");
    assert_eq!(face(3725), "1:02:05");
    assert_eq!(face(36000), "10:00:00");
}

#[test]
fn a_length_of_time_is_told_in_words_with_the_tenths_of_a_short_one() {
    let secs = Duration::from_secs;
    assert_eq!(in_words(Duration::from_millis(2300)), "2.3s");
    assert_eq!(in_words(Duration::from_millis(9990)), "9.9s");
    assert_eq!(in_words(Duration::from_millis(40)), "0.0s");
    assert_eq!(in_words(secs(10)), "10s");
    assert_eq!(in_words(secs(59)), "59s");
    assert_eq!(in_words(secs(83)), "1m 23s");
    assert_eq!(in_words(secs(3600)), "1h 0m 0s");
    assert_eq!(in_words(secs(3725)), "1h 2m 5s");
    assert_eq!(took_text(secs(83), How::Done), "Took 1m 23s");
    assert_eq!(took_text(secs(83), How::Failed), "Failed after 1m 23s");
    assert_eq!(took_text(secs(5), How::Stopped), "Stopped after 5.0s");
}
