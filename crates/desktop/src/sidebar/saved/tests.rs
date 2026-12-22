use super::{super::Entry, *};

fn chat(id: &str, updated: u64, first: &str) -> SavedChat {
    SavedChat {
        version: VERSION,
        id: id.into(),
        started: updated,
        updated,
        entries: vec![
            Kept::User { text: first.into() },
            Kept::Note {
                text: "Opened the page".into(),
                detail: "https://example.org/".into(),
            },
            Kept::Reply {
                text: "Done.".into(),
            },
            Kept::Sources {
                pages: vec![("Example".into(), "https://example.org/".into())],
            },
        ],
        lines: vec![KeptLine {
            v: 1,
            ts: "2026-12-07T10:00:00Z".into(),
            run: "20261207-100000-abcd".into(),
            item: Item::User {
                via: Default::default(),
                text: first.into(),
                files: Vec::new(),
            },
        }],
    }
}

#[test]
fn a_chat_comes_back_as_it_was_kept() {
    let folder = tempfile::tempdir().unwrap();
    let kept = chat("1-aa", 10, "Find a flight\nto Seoul");
    save(folder.path(), &kept).unwrap();
    assert_eq!(load(folder.path(), "1-aa"), Some(kept.clone()));
    // The thread's lines survive the trip, and become lines again.
    let line: Line = kept.lines[0].clone().into();
    assert_eq!(KeptLine::from(&line), kept.lines[0]);
}

#[test]
fn the_list_has_the_latest_chat_first_and_names_it_by_its_first_ask() {
    let folder = tempfile::tempdir().unwrap();
    save(folder.path(), &chat("1-aa", 10, "Old task")).unwrap();
    save(folder.path(), &chat("2-bb", 30, "New task\nwith more")).unwrap();
    save(folder.path(), &chat("3-cc", 20, "Middle task")).unwrap();
    let titles: Vec<_> = list(folder.path())
        .into_iter()
        .map(|summary| summary.title)
        .collect();
    assert_eq!(titles, ["New task…", "Middle task", "Old task"]);
}

#[test]
fn a_file_that_cannot_be_read_is_left_out_and_left_alone() {
    let folder = tempfile::tempdir().unwrap();
    save(folder.path(), &chat("1-aa", 10, "Task")).unwrap();
    fs::write(folder.path().join("2-bb.json"), "{ not json").unwrap();
    fs::write(folder.path().join("notes.txt"), "x").unwrap();
    assert_eq!(list(folder.path()).len(), 1);
    assert!(folder.path().join("2-bb.json").exists());
}

#[test]
fn a_name_cannot_lead_out_of_the_folder() {
    let folder = tempfile::tempdir().unwrap();
    assert!(load(folder.path(), "../secret").is_none());
    assert!(save(folder.path(), &chat("../x", 1, "Task")).is_err());
    assert!(valid(&new_id()));
}

#[test]
fn only_the_latest_chats_are_kept() {
    let folder = tempfile::tempdir().unwrap();
    for index in 0..KEPT + 5 {
        save(
            folder.path(),
            &chat(&format!("{index}-aa"), index as u64, "Task"),
        )
        .unwrap();
    }
    assert_eq!(chat_files(folder.path()).count(), KEPT);
}

#[test]
fn what_waits_for_the_person_is_not_kept() {
    assert_eq!(
        Entry::NeedsKey { task: "x".into() }.kept(),
        None,
        "a task that waits for a key is asked again"
    );
    assert_eq!(
        Entry::Reply("Hi".into())
            .kept()
            .map(Kept::entry)
            .map(|entry| matches!(entry, Entry::Reply(text) if text == "Hi")),
        Some(true)
    );
}

#[test]
fn how_long_a_task_took_is_kept_with_the_chat() {
    let took = Entry::Took {
        millis: 83_400,
        how: super::super::timer::How::Failed,
        cost: 0.0125,
        stages: Vec::new(),
    };
    let kept = took.kept().expect("the length of a task is kept");
    let json = serde_json::to_string(&kept).unwrap();
    assert_eq!(
        json,
        r#"{"t":"took","millis":83400,"how":"failed","cost":0.0125}"#
    );
    let back: Kept = serde_json::from_str(&json).unwrap();
    assert!(matches!(
        back.entry(),
        Entry::Took {
            millis: 83_400,
            how: super::super::timer::How::Failed,
            cost,
            ..
        } if cost == 0.0125
    ));
    // A line written with no word of how the task ended is one of a task that finished.
    let plain: Kept = serde_json::from_str(r#"{"t":"took","millis":900}"#).unwrap();
    assert!(matches!(
        plain.entry(),
        Entry::Took {
            millis: 900,
            how: super::super::timer::How::Done,
            cost,
            ..
        } if cost == 0.
    ));
}

#[test]
fn the_list_keeps_what_was_first_asked_whole_for_its_copy_button() {
    let dir = tempfile::tempdir().unwrap();
    let first = "Find the cheapest flight to Busan\nand book the aisle seat";
    save(dir.path(), &chat("1-aa", 10, first)).unwrap();
    let chats = list(dir.path());
    assert_eq!(chats[0].title, "Find the cheapest flight to Busan…");
    assert_eq!(chats[0].first, first);
}

/// The chat has one file, and what is there of it last changed `ago`.
fn with_a_file(folder: &Path, id: &str, ago: Duration) {
    let files = files_of(folder, id).unwrap();
    fs::create_dir(&files).unwrap();
    fs::write(files.join("notes.txt"), "words").unwrap();
    for path in [files, file_of(folder, id)] {
        if let Ok(file) = fs::File::open(path) {
            file.set_modified(SystemTime::now() - ago).unwrap();
        }
    }
}

const HOUR: Duration = Duration::from_secs(60 * 60);

#[test]
fn a_chats_files_go_with_it() {
    let folder = tempfile::tempdir().unwrap();
    let place = |id: &str| folder.path().join(id).join("notes.txt");
    for (id, ago) in [("1-aaaa", 3 * HOUR), ("2-bbbb", 2 * HOUR)] {
        save(folder.path(), &chat(id, 10, "Task")).unwrap();
        with_a_file(folder.path(), id, ago);
    }
    delete(folder.path(), "2-bbbb");
    assert!(place("1-aaaa").exists() && !folder.path().join("2-bbbb").exists());
    assert!(load(folder.path(), "2-bbbb").is_none());
    // The chat that falls off the end of the kept ones takes its files along.
    for index in 3..KEPT + 3 {
        save(folder.path(), &chat(&format!("{index}-cc"), 10, "Task")).unwrap();
    }
    assert!(load(folder.path(), "1-aaaa").is_none());
    assert!(!folder.path().join("1-aaaa").exists());
    // A name that leads out of the folder is nobody's.
    fs::create_dir(folder.path().join("inner")).unwrap();
    delete(&folder.path().join("inner"), "../3-cc");
    assert!(load(folder.path(), "3-cc").is_some());
}

#[test]
fn a_chat_whose_run_still_makes_files_is_not_the_one_that_goes() {
    let folder = tempfile::tempdir().unwrap();
    let old = |id: &str| {
        save(folder.path(), &chat(id, 10, "Task")).unwrap();
        with_a_file(folder.path(), id, 5 * HOUR);
    };
    old("1-aaaa");
    old("2-bbbb");
    // The run of the older one wrote another file: nothing was said meanwhile, so its own file is as it was.
    fs::write(folder.path().join("1-aaaa/table.csv"), "a,b").unwrap();
    for index in 3..KEPT + 2 {
        save(folder.path(), &chat(&format!("{index}-cc"), 10, "Task")).unwrap();
    }
    assert!(folder.path().join("1-aaaa/table.csv").exists());
    assert!(load(folder.path(), "2-bbbb").is_none());
}

#[test]
fn files_whose_chat_never_came_are_let_go_of_after_a_day() {
    let folder = tempfile::tempdir().unwrap();
    // One waits for its message, one waited in vain, and one is nothing `new_id` could have made.
    with_a_file(folder.path(), "1766400000-ab12", HOUR);
    with_a_file(folder.path(), "1766300000-cd34", 25 * HOUR);
    with_a_file(folder.path(), "notes", 25 * HOUR);
    save(folder.path(), &chat("1766200000-ef56", 10, "Task")).unwrap();
    with_a_file(folder.path(), "1766200000-ef56", 25 * HOUR);
    save(folder.path(), &chat("1766400500-ab12", 20, "Task")).unwrap();
    let there = |id: &str| folder.path().join(id).join("notes.txt").exists();
    assert!(there("1766400000-ab12") && there("notes") && there("1766200000-ef56"));
    assert!(!folder.path().join("1766300000-cd34").exists());
    assert_eq!(
        began(&new_id()).map(|at| at.abs_diff(now()) < 5),
        Some(true)
    );
}
