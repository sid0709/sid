use std::{
    ffi::OsString,
    fs,
    path::PathBuf,
    time::{Duration, Instant},
};

use sid_harness::mission::{AskAnswer, AskId, How, Intent, RunState};

use super::{BEGIN, NOBODY, Next, SETTLE, STOPPING, Standing, Watch, newest, task_file};

fn standing(run: RunState) -> Standing {
    Standing {
        run,
        ended: None,
        asks: Vec::new(),
        cost: 0.5,
    }
}

fn ended(how: How) -> Standing {
    Standing {
        ended: Some((how, "20 euros".into())),
        ..standing(RunState::Idle)
    }
}

#[test]
fn only_an_owned_sid_takes_a_task() {
    let named = Some(OsString::from("task.json"));
    assert_eq!(
        task_file(true, named.clone()),
        Some(PathBuf::from("task.json"))
    );
    assert_eq!(task_file(false, named), None);
    assert_eq!(task_file(true, Some(OsString::new())), None);
    assert_eq!(task_file(true, None), None);
}

#[test]
fn a_run_that_ends_is_told_with_its_last_words() {
    let start = Instant::now();
    let mut watch = Watch::new(start, None);
    assert_eq!(watch.next(&standing(RunState::Idle), start), Next::Wait);
    assert_eq!(watch.next(&standing(RunState::Working), start), Next::Wait);
    let done = ended(How::Done);
    assert_eq!(watch.next(&done, start), Next::Finish);
    let told = watch.outcome(&done, 3., &PathBuf::from("no-such-folder"));
    assert_eq!(
        (
            told.answer.as_str(),
            told.done,
            told.cut,
            told.cost,
            told.folder
        ),
        ("20 euros", true, "", 0.5, None)
    );
    let failed = watch.outcome(&ended(How::Failed), 3., &PathBuf::from("none"));
    assert_eq!((failed.done, failed.cut), (false, "ended"));
}

#[test]
fn a_run_that_never_begins_is_given_up() {
    let start = Instant::now();
    let mut watch = Watch::new(start, None);
    let later = start + BEGIN + Duration::from_secs(1);
    assert_eq!(watch.next(&standing(RunState::Idle), later), Next::Finish);
}

#[test]
fn nobody_gives_leave_or_knows_a_detail() {
    let start = Instant::now();
    let mut watch = Watch::new(start, None);
    let ask = AskId {
        leg: 1,
        id: "q1".into(),
    };
    let mut asked = standing(RunState::Awaiting { ask: ask.clone() });
    asked.asks = vec![(ask.clone(), true)];
    let answer = AskAnswer::Decision {
        allow: false,
        said: "No".into(),
    };
    assert_eq!(
        watch.next(&asked, start),
        Next::Tell(Intent::Answer {
            ask: ask.clone(),
            answer
        })
    );
    asked.asks = vec![(ask.clone(), false)];
    assert_eq!(watch.next(&asked, start), Next::Tell(Intent::Skip { ask }));
}

#[test]
fn a_page_handed_over_is_answered_three_times_and_then_stopped() {
    let start = Instant::now();
    let mut watch = Watch::new(start, None);
    let over = standing(RunState::Handoff {
        message: "a check".into(),
    });
    let away = Next::Tell(Intent::Type {
        text: NOBODY.into(),
    });
    let mut now = start;
    for _ in 0..3 {
        assert_eq!(watch.next(&over, now), away);
        assert_eq!(
            watch.next(&over, now),
            Next::Wait,
            "it is not said twice at once"
        );
        now += SETTLE + Duration::from_secs(1);
    }
    assert_eq!(watch.next(&over, now), Next::Tell(Intent::Stop));
    assert_eq!(watch.next(&over, now), Next::Wait);
    let stopped = ended(How::Stopped);
    assert_eq!(watch.next(&stopped, now), Next::Finish);
    assert_eq!(
        watch.outcome(&stopped, 1., &PathBuf::from("none")).cut,
        "hands"
    );
}

#[test]
fn a_run_past_its_time_is_stopped_and_not_waited_for_long() {
    let start = Instant::now();
    let limit = Duration::from_secs(60);
    let mut watch = Watch::new(start, Some(limit));
    let working = standing(RunState::Working);
    assert_eq!(
        watch.next(&working, start + limit),
        Next::Tell(Intent::Stop)
    );
    let late = start + limit + STOPPING + Duration::from_secs(1);
    assert_eq!(watch.next(&working, late), Next::Finish);
    let told = watch.outcome(&working, 90., &PathBuf::from("none"));
    assert_eq!((told.done, told.cut), (false, "time"));
}

#[test]
fn the_last_run_folder_is_the_one_that_began_last() {
    let root = std::env::temp_dir().join(format!("sid-bench-{}", std::process::id()));
    for name in ["20261223-100000-aaaa", "20261223-110000-0000"] {
        fs::create_dir_all(root.join(name)).expect("a folder is made");
    }
    fs::write(root.join("z.txt"), "a file is no run").expect("a file is written");
    assert_eq!(newest(&root), Some(root.join("20261223-110000-0000")));
    fs::remove_dir_all(&root).expect("the folder is removed");
}
