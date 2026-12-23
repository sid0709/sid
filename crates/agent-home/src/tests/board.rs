//! The wires, the day's rail and the window's shape.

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
fn the_wires_show_what_the_mission_shown_uses_and_are_no_control() {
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
    // The wires are for a mission: there is none, and nothing hangs on them.
    assert!(!stage.shows("fa-node-0"));

    let key = stage.begin("Find the invoice from Hanbit");
    assert!(
        !stage.shows("fa-node-0"),
        "a mission that used nothing has no wires"
    );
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
    // What it uses is one node, and not the others of the list.
    assert!(stage.shows("fa-node-0") && !stage.shows("fa-node-1"));
    // Which resource a mission uses is the agent's: a click on one asks nothing of the window.
    stage.click("fa-node-0");
    assert_eq!(stage.asked(), []);
}

#[test]
fn the_rail_shows_what_waits_and_its_lines_send_what_the_person_does() {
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
    // A reminder that came is on the rail; its line is done, put off, or made a mission.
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
        files: Vec::new(),
    };
    assert_eq!(stage.asked(), [start]);
}

#[test]
fn a_narrow_window_has_no_rail_and_the_dark_theme_draws() {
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
    let done = format!("fa-today-{}-Done", items[0].key());
    stage
        .home
        .update(stage.cx, |home, cx| home.show_today(items, false, cx));
    stage.cx.run_until_parked();
    stage.begin("Find a morning flight to Jeju");
    assert!(stage.shows(&done) && stage.shows("fa-to-browser"));
    // With no room for the rail the day is not drawn, and the way back to the tabs stays.
    stage.cx.simulate_resize(size(px(1000.), px(720.)));
    stage.cx.run_until_parked();
    assert!(!stage.shows(&done) && stage.shows("fa-to-browser") && stage.shows("fa-new-mission"));
    // The window's theme and ground are the screen's.
    stage.home.update(stage.cx, |home, cx| {
        home.set_look(true, design_tokens::plain_frame(true), cx)
    });
    stage.cx.run_until_parked();
    assert!(stage.home.read_with(stage.cx, |home, _| home.dark));
    // The composer holds the Stop of the mission at work.
    assert!(stage.shows("fa-stop") && stage.shows("fa-new-mission"));
}

#[test]
fn the_view_is_drawn_again_only_for_a_note_and_for_the_minute() {
    let mut app = TestAppContext::single();
    let mut stage = Stage::open(&mut app);
    // 10 s into a minute.
    let wall = 3_600_000 + 10_000;
    stage.home.update(stage.cx, |home, _| {
        assert_eq!(
            home.next_beat_at(wall),
            std::time::Duration::from_millis(50_020),
            "no note: drawn again when the next minute begins, for what says how long ago"
        );
    });
    // A mission at work moves nothing: its ring and its wires stand still.
    stage.begin("Find the invoice from Hanbit");
    stage.home.update(stage.cx, |home, _| {
        assert_eq!(
            home.next_beat_at(wall),
            std::time::Duration::from_millis(50_020)
        );
    });
    stage.home.update(stage.cx, |home, cx| {
        // A note is drawn away once, when its time is over, before the next minute.
        home.say("Kept in your vault", cx);
        let beat = home.next_beat_at(3_600_000);
        assert!(
            beat > std::time::Duration::from_secs(3) && beat < std::time::Duration::from_secs(13),
            "{beat:?}"
        );
    });
}
