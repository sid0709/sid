//! The board, the Today rail and the window's shape.

use std::time::{SystemTime, UNIX_EPOCH};

use gpui::{TestAppContext, px, size};
use sid_harness::{
    mission::{
        Change,
        agenda::{self, Feed, Reminder, Source},
    },
    resource::{ResourceEvent, ResourceKey, ResourceKind, ResourceStatus},
};

use super::Stage;
use crate::{LiveRequest, ResourceInfo, TodayAction};

fn info(kind: ResourceKind, id: &str, title: &str) -> ResourceInfo {
    ResourceInfo {
        key: ResourceKey {
            kind,
            id: id.into(),
        },
        title: title.into(),
        description: String::new(),
    }
}

fn now_ms() -> u64 {
    let since = SystemTime::now().duration_since(UNIX_EPOCH);
    since.map_or(0, |since| since.as_millis() as u64)
}

#[test]
fn the_board_shows_the_profile_s_resources_and_folds_to_one_line() {
    let mut app = TestAppContext::single();
    let mut stage = Stage::open(&mut app);
    stage.home.update(stage.cx, |home, cx| {
        let memory = vec![info(ResourceKind::Memory, "field:office", "work/office.md")];
        home.set_resource_catalog(true, memory, cx);
        let rest = vec![
            info(ResourceKind::Skill, "search", "Search the web"),
            info(ResourceKind::App, "gmail", "Gmail"),
        ];
        home.set_resource_catalog(false, rest, cx);
    });
    stage.cx.run_until_parked();
    // The resources wait round Sid in the first state too.
    assert!(stage.shows("fa-node-0") && stage.shows("fa-node-1") && stage.shows("fa-node-2"));
    assert!(!stage.shows("fa-fold"));

    let key = stage.begin("Find the invoice from Hanbit");
    let started = ResourceEvent {
        run_id: "r1".into(),
        step: 1,
        sequence: 1,
        kind: ResourceKind::App,
        id: "gmail".into(),
        title: "Gmail".into(),
        status: ResourceStatus::Started,
        purpose: None,
        related: None,
    };
    let used = Change::Resources {
        events: vec![started],
    };
    stage.run_says(key, used);
    assert!(stage.shows("fa-node-2") && stage.shows("fa-fold"));
    // Which resource a mission uses is the agent's: a click on one asks nothing of the window.
    stage.click("fa-node-2");
    assert_eq!(stage.asked(), []);
    stage.click("fa-fold");
    assert!(!stage.shows("fa-node-0") && stage.shows("fa-fold"));
    stage.click("fa-fold");
    assert!(stage.shows("fa-node-0"));
}

#[test]
fn today_opens_for_what_waits_and_its_lines_send_what_the_person_does() {
    let mut app = TestAppContext::single();
    let mut stage = Stage::open(&mut app);
    let now = now_ms();
    let reminder = Reminder {
        id: "r1".into(),
        text: "Call the dentist".into(),
        when: "Once".into(),
        next_ms: None,
        due_ms: Some(now.saturating_sub(60_000)),
        snoozed_ms: None,
        paused: false,
    };
    let feed = Feed {
        reminders: vec![reminder],
        ..Feed::default()
    };
    let items = agenda::today(std::iter::empty(), &feed, now);
    let key = items[0].key();
    stage
        .home
        .update(stage.cx, |home, cx| home.show_today(items, false, cx));
    stage.cx.run_until_parked();
    // A reminder that came opens Today by itself; its line is done, put off, or made a mission.
    let done = format!("fa-today-{key}-Done");
    assert!(stage.shows(&done));
    stage.click(&done);
    let source = Source::Reminder { id: "r1".into() };
    let asked = LiveRequest::Today {
        source,
        action: TodayAction::Done,
    };
    assert_eq!(stage.asked(), [asked]);
    stage.click(&format!("fa-today-{key}-Make it a mission"));
    stage.click("fa-send");
    let start = LiveRequest::Start {
        goal: "Call the dentist".into(),
    };
    assert_eq!(stage.asked(), [start]);
    // The person closes it, and it stays closed while the reminder waits.
    stage.click("fa-today");
    assert!(!stage.shows(&done));
}

#[test]
fn a_narrow_window_keeps_one_side_panel_and_the_dark_theme_draws() {
    let mut app = TestAppContext::single();
    let mut stage = Stage::open(&mut app);
    stage.cx.simulate_resize(size(px(1000.), px(720.)));
    let now = now_ms();
    let reminder = Reminder {
        id: "r1".into(),
        text: "Call the dentist".into(),
        when: "Once".into(),
        next_ms: None,
        due_ms: Some(now.saturating_sub(60_000)),
        snoozed_ms: None,
        paused: false,
    };
    let feed = Feed {
        reminders: vec![reminder],
        ..Feed::default()
    };
    let items = agenda::today(std::iter::empty(), &feed, now);
    let done = format!("fa-today-{}-Done", items[0].key());
    stage
        .home
        .update(stage.cx, |home, cx| home.show_today(items, false, cx));
    stage.begin("Find a morning flight to Jeju");
    // Both panels have something to show; with room for one, Missions stays until the person asks for Today.
    assert!(stage.shows("fa-new-mission-panel") && !stage.shows(&done));
    stage.click("fa-today");
    assert!(stage.shows(&done) && !stage.shows("fa-new-mission-panel"));
    stage.click("fa-dark");
    assert!(stage.home.read_with(stage.cx, |home, _| home.dark));
    assert!(stage.shows(&done));
}

#[test]
fn the_board_moves_only_while_a_mission_works() {
    let mut app = TestAppContext::single();
    let mut stage = Stage::open(&mut app);
    // The stage opens calm; here the board may move.
    stage.home.update(stage.cx, |home, cx| home.toggle_calm(cx));
    stage.cx.run_until_parked();
    // 10 s into a minute.
    let wall = 3_600_000 + 10_000;
    let still = stage.home.update(stage.cx, |home, _| {
        assert!(!home.lively());
        assert_eq!(
            home.next_beat_at(wall),
            std::time::Duration::from_millis(50_020),
            "nothing at work and no note: drawn again when the next minute begins, for what says how long ago"
        );
        home.motion_ms()
    });
    std::thread::sleep(std::time::Duration::from_millis(5));
    stage.cx.run_until_parked();
    stage.home.update(stage.cx, |home, _| {
        assert_eq!(
            home.motion_ms(),
            still,
            "the board's clock stands while nothing works"
        );
    });

    let key = stage.begin("Find the invoice from Hanbit");
    stage.home.update(stage.cx, |home, _| {
        assert!(home.lively());
        assert_eq!(home.next_beat_at(wall), crate::frame::STEP);
    });

    let done = Change::Finished {
        answered: true,
        text: "It is in the mail of 3 December.".into(),
        sources: Vec::new(),
    };
    stage.run_says(key, done);
    stage.home.update(stage.cx, |home, cx| {
        assert!(!home.lively());
        // A note is drawn away once, when its time is over, before the next minute.
        home.say("Kept in your vault", cx);
        let beat = home.next_beat_at(3_600_000);
        assert!(
            beat > std::time::Duration::from_secs(3) && beat < std::time::Duration::from_secs(13),
            "{beat:?}"
        );
    });
}

#[test]
fn a_step_of_the_board_draws_the_backdrop_and_keeps_the_rest() {
    let mut app = TestAppContext::single();
    let mut stage = Stage::open(&mut app);
    stage.home.update(stage.cx, |home, cx| home.toggle_calm(cx));
    stage.begin("Find the invoice from Hanbit");
    let drawn = || crate::view::CONTENT_DRAWN.with(|drawn| drawn.get());
    let moved = || crate::view::BACKDROP_DRAWN.with(|drawn| drawn.get());
    // The first beat draws the content for the minute it is in.
    stage.cx.executor().advance_clock(crate::frame::STEP);
    stage.cx.run_until_parked();
    let (before, backdrop) = (drawn(), moved());
    for _ in 0..6 {
        stage.cx.executor().advance_clock(crate::frame::STEP);
        stage.cx.run_until_parked();
    }
    assert_eq!(
        moved(),
        backdrop + 6,
        "the backdrop takes a step at each beat"
    );
    // At most once more, should a minute of the wall clock begin meanwhile.
    assert!(drawn() <= before + 1, "{} then {}", before, drawn());
    assert!(stage.shows("fa-send"), "what was kept still answers");
}
