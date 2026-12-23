//! The first state, the missions' cards and the composer.

use gpui::TestAppContext;
use sid_harness::mission::{Change, Intent, RunCommand, Source};

use super::Stage;
use crate::LiveRequest;

const FLIGHT: &str = "Find a morning flight to Jeju";

fn tell(mission: u64, intent: Intent) -> Vec<LiveRequest> {
    vec![LiveRequest::Tell {
        mission,
        intent,
        files: Vec::new(),
    }]
}

#[test]
fn the_first_state_is_sid_and_the_composer_and_words_begin_a_mission() {
    let mut app = TestAppContext::single();
    let mut stage = Stage::open(&mut app);
    // No conversation and no mission yet: the desk with a few ways to begin, the composer, and the row of missions
    // with only the card that begins one.
    assert!(stage.shows("fa-send") && stage.shows("fa-starter-0"));
    assert!(stage.shows("fa-new-mission") && !stage.shows("fa-mission-head-1"));
    stage.send(FLIGHT);
    assert_eq!(
        stage.asked(),
        [LiveRequest::Start {
            goal: FLIGHT.into(),
            files: Vec::new(),
        }]
    );
    // Return in the composer sends too, and empty words send nothing.
    stage.write("  ");
    stage.click("fa-send");
    assert_eq!(stage.asked(), []);
    stage.write(FLIGHT);
    stage
        .home
        .clone()
        .update_in(stage.cx, |home, window, cx| home.focus_prompt(window, cx));
    stage.cx.simulate_keystrokes("enter");
    assert_eq!(
        stage.asked(),
        [LiveRequest::Start {
            goal: FLIGHT.into(),
            files: Vec::new(),
        }]
    );
    stage.click("fa-starter-0");
    let start = LiveRequest::Start {
        goal: "What can you do?".into(),
        files: Vec::new(),
    };
    assert_eq!(stage.asked(), [start]);
}

/// The window counts, and the card of the mission's run says it: while it works, and once it is over.
#[test]
fn a_mission_says_how_long_it_has_gone_and_what_it_has_cost() {
    let mut app = TestAppContext::single();
    let mut stage = Stage::open(&mut app);
    let key = stage.begin(FLIGHT);
    let step = Change::Step {
        text: "Opening the list of flights".into(),
    };
    stage.run_says(key, step);
    assert!(!stage.shows("fa-count-1"), "nothing was counted yet");
    stage.count = Some("0:42 · $0.04");
    stage.hand_in();
    // At the right end of the card's first row.
    let count = stage.at("fa-count-1").expect("the count is on the card");
    let panel = stage.at("fa-panel").expect("the panel is drawn");
    assert!(count.left() > panel.center().x && count.right() < panel.right());
    let answer = Change::Finished {
        answered: true,
        text: "The first one leaves at 6:30.".into(),
        sources: Vec::new(),
    };
    stage.count = Some("1:05 · $0.06");
    stage.run_says(key, answer);
    assert!(stage.shows("fa-count-1"));
}

#[test]
fn a_mission_at_work_has_its_card_and_the_person_takes_its_tab_and_gives_it_back() {
    let mut app = TestAppContext::single();
    let mut stage = Stage::open(&mut app);
    let key = stage.begin(FLIGHT);
    // The mission has its card in the row and the header offers what a run at work allows.
    assert!(stage.shows("fa-mission-head-1") && stage.shows("fa-new-mission"));
    assert!(stage.shows("fa-take-1") && stage.shows("fa-stop-1") && stage.shows("fa-tab-1"));
    assert!(!stage.shows("fa-give-1") && !stage.shows("fa-dismiss-1"));
    stage.click("fa-tab-1");
    assert_eq!(stage.asked(), [LiveRequest::OpenTab { mission: key }]);

    stage.click("fa-take-1");
    assert_eq!(stage.asked.borrow().as_slice(), tell(key, Intent::TakeOver));
    assert_eq!(stage.carry_out().taken, Some(true));
    assert!(stage.snapshot(key).taken);
    assert!(stage.shows("fa-give-1") && !stage.shows("fa-take-1"));

    stage.click("fa-give-1");
    assert_eq!(stage.asked.borrow().as_slice(), tell(key, Intent::GiveBack));
    assert_eq!(stage.carry_out().taken, Some(false));
    assert!(stage.shows("fa-take-1") && !stage.shows("fa-give-1"));

    // Stop is the harness's to allow; the window then stops the run, and the card shows how it ended.
    stage.click("fa-stop-1");
    assert!(stage.carry_out().stop);
    let stopped = Change::Stopped {
        message: "Stopped.".into(),
    };
    stage.run_says(key, stopped);
    assert!(!stage.shows("fa-stop-1") && !stage.shows("fa-take-1"));
    assert!(stage.shows("fa-again-1") && stage.shows("fa-dismiss-1"));
}

#[test]
fn while_the_mission_works_the_composer_holds_its_stop_and_the_arrow_comes_with_words() {
    let mut app = TestAppContext::single();
    let mut stage = Stage::open(&mut app);
    let key = stage.begin(FLIGHT);
    // An empty field while the run works: its Stop stands where the arrow was.
    assert!(stage.shows("fa-stop") && !stage.shows("fa-send"));
    // Words to tell the run bring the arrow back beside it.
    stage.write("Only direct flights");
    assert!(stage.shows("fa-stop") && stage.shows("fa-send"));
    stage.write("");
    stage.click("fa-stop");
    assert_eq!(stage.asked.borrow().as_slice(), tell(key, Intent::Stop));
    assert!(stage.carry_out().stop);
    let stopped = Change::Stopped {
        message: "Stopped.".into(),
    };
    stage.run_says(key, stopped);
    // A run that ended has no Stop: the arrow goes on with the mission.
    assert!(!stage.shows("fa-stop") && stage.shows("fa-send"));
}

#[test]
fn the_composer_takes_several_lines_and_return_still_sends() {
    let mut app = TestAppContext::single();
    let mut stage = Stage::open(&mut app);
    stage
        .home
        .clone()
        .update_in(stage.cx, |home, window, cx| home.focus_prompt(window, cx));
    stage.cx.simulate_input("Find a morning flight");
    stage.cx.run_until_parked();
    let first = stage.at("fa-composer").expect("the composer").size.height;
    // Shift-Return breaks the line, and the field grows with the lines.
    stage.cx.simulate_keystrokes("shift-enter");
    stage.cx.simulate_input("to Jeju");
    stage.cx.simulate_keystrokes("shift-enter");
    stage.cx.simulate_input("and back on Sunday");
    stage.cx.run_until_parked();
    let typed = stage
        .home
        .read_with(stage.cx, |home, cx| home.prompt.read(cx).text().to_owned());
    assert_eq!(typed, "Find a morning flight\nto Jeju\nand back on Sunday");
    let three = stage.at("fa-composer").expect("the composer").size.height;
    assert!(three > first, "{three:?} is not taller than {first:?}");
    // Up goes a line up, and Down back to the end, where typing goes on.
    stage.cx.simulate_keystrokes("up");
    stage.cx.simulate_keystrokes("down");
    stage.cx.simulate_input("!");
    // Return sends the lines as they are.
    stage.cx.simulate_keystrokes("enter");
    assert_eq!(
        stage.asked(),
        [LiveRequest::Start {
            goal: "Find a morning flight\nto Jeju\nand back on Sunday!".into(),
            files: Vec::new(),
        }]
    );
}

#[test]
fn how_much_the_person_takes_part_is_chosen_under_the_composer_and_waits_while_a_mission_works() {
    let mut app = TestAppContext::single();
    let mut stage = Stage::open(&mut app);
    // The pill opens its menu; a choice goes to the window as the app's setting, and the menu closes.
    stage.click("fa-participation");
    assert!(stage.shows("fa-participation-steps") && stage.shows("fa-participation-auto"));
    stage.click("fa-participation-steps");
    assert_eq!(
        stage.asked(),
        [LiveRequest::Participation(crate::Participation::Steps)]
    );
    assert!(!stage.shows("fa-participation-menu"));
    // While the mission shown works, the pill waits: a mission keeps the way it began.
    stage.begin(FLIGHT);
    stage.click("fa-participation");
    assert!(!stage.shows("fa-participation-menu"));
}

#[test]
fn the_composer_speaks_to_the_mission_shown_and_new_mission_begins_another() {
    let mut app = TestAppContext::single();
    let mut stage = Stage::open(&mut app);
    let key = stage.begin(FLIGHT);
    // While its run works, words steer it.
    stage.send("Only direct flights");
    let steer = Intent::Type {
        text: "Only direct flights".into(),
    };
    assert_eq!(stage.asked.borrow().as_slice(), tell(key, steer));
    let told = stage.carry_out().commands;
    let message = RunCommand::Message {
        text: "Only direct flights".into(),
    };
    assert_eq!(told, [message]);
    // New mission: the conversation is put away, the desk is back, and the words begin another, beside the first.
    stage.click("fa-new-mission");
    assert!(stage.shows("fa-starter-0") && !stage.shows("fa-take-1"));
    stage.send("Summarize my unread mail");
    let start = LiveRequest::Start {
        goal: "Summarize my unread mail".into(),
        files: Vec::new(),
    };
    assert_eq!(stage.asked(), [start]);
    let second = stage.begin("Summarize my unread mail");
    // The mission that just began is the one shown: words go to it.
    stage.send("Only today’s");
    let steer = Intent::Type {
        text: "Only today’s".into(),
    };
    assert_eq!(stage.asked(), tell(second, steer));
    // A click on the first card brings its conversation back, and the words go there.
    stage.click("fa-mission-head-1");
    stage.send("Before nine");
    let steer = Intent::Type {
        text: "Before nine".into(),
    };
    assert_eq!(stage.asked(), tell(key, steer));
}

#[test]
fn a_mission_that_ended_shows_its_result_its_sources_and_goes_on_or_leaves() {
    let mut app = TestAppContext::single();
    let mut stage = Stage::open(&mut app);
    let key = stage.begin(FLIGHT);
    stage.run_says(
        key,
        Change::Step {
            text: "Comparing three airlines".into(),
        },
    );
    let source = Source {
        label: "Korean Air".into(),
        url: "https://www.koreanair.com/".into(),
    };
    let done = Change::Finished {
        answered: true,
        text: "KE1201 leaves Gimpo at 07:05.".into(),
        sources: vec![source],
    };
    stage.run_says(key, done);
    assert!(!stage.shows("fa-stop-1") && !stage.shows("fa-take-1"));
    assert!(
        stage.shows("fa-again-1") && stage.shows("fa-dismiss-1") && stage.shows("fa-ended-tab-1")
    );
    // The lines are the person's, the step, Sid's answer, its sources and how long it took: the sources open.
    stage.click("fa-source-1-3-0");
    let link = LiveRequest::OpenLink {
        address: "https://www.koreanair.com/".into(),
    };
    assert_eq!(stage.asked(), [link]);
    // The trail opens and closes on the card.
    stage.click("fa-trail-1");
    stage.click("fa-trail-1");
    // Words after the end go on with the mission: the harness says a run begins on them.
    stage.send("And the way back on Sunday?");
    let begun = stage.carry_out().begin;
    assert_eq!(begun.as_deref(), Some("And the way back on Sunday?"));
    // Run again sends the first words again.
    stage.click("fa-again-1");
    let again = Intent::Type {
        text: FLIGHT.into(),
    };
    assert_eq!(stage.asked(), tell(key, again));
    // Dismiss takes the card away: the window lets the mission go, and the first state is back.
    stage.click("fa-dismiss-1");
    assert_eq!(stage.asked(), [LiveRequest::Dismiss { mission: key }]);
    stage.missions.clear();
    stage.hand_in();
    assert!(!stage.shows("fa-mission-head-1") && stage.shows("fa-starter-0"));
}

#[test]
fn with_none_picked_the_mission_that_waits_on_the_person_is_the_one_shown() {
    let mut app = TestAppContext::single();
    let mut stage = Stage::open(&mut app);
    let first = stage.begin(FLIGHT);
    let second = stage.begin("Summarize my unread mail");
    // The first stops for the person; the second, which began last, is still the one shown.
    let handoff = Change::Handoff {
        message: "Sign in to the airline, then continue.".into(),
    };
    stage.run_says(first, handoff);
    assert!(!stage.shows("fa-continue-handoff-1"));
    // Once the second leaves, the one that waits is shown, with what it waits for.
    stage.missions.retain(|(key, _)| *key != second);
    stage.hand_in();
    assert!(stage.shows("fa-continue-handoff-1"));
    stage.click("fa-continue-handoff-1");
    assert_eq!(
        stage.asked.borrow().as_slice(),
        tell(first, Intent::Continue)
    );
    assert_eq!(stage.carry_out().commands, [RunCommand::Continue]);
    assert!(!stage.shows("fa-continue-handoff-1"));
}
