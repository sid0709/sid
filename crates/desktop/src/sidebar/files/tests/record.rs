//! Files in the record of a chat: one line for each file a run made, and all of them found again with the chat.

use std::path::PathBuf;

use serde_json::{Value, json};
use sid_harness::{
    mission::{Change, MadeFile},
    work::Handed,
};

use super::*;
use crate::sidebar::{
    entry::tests::{begin, finished, show},
    saved::Kept,
};

fn made(files: &Workspace, name: &str, words: &str, note: &str) -> MadeFile {
    let file = files
        .write(name, words.as_bytes(), Origin::Made, note)
        .unwrap();
    MadeFile::of(&file, files)
}

#[test]
fn the_files_an_answer_names_stand_right_under_it() {
    in_a_panel(|sidebar, cx| {
        let files = files(sidebar);
        begin(sidebar, cx);
        for name in ["plan.pdf", "photo.png"] {
            let file = made(&files, name, "one", "");
            show(sidebar, Change::File { file }, cx);
        }
        show(sidebar, finished("It is all in plan.pdf."), cx);
        let kinds: Vec<&str> = sidebar
            .transcript
            .iter()
            .filter_map(|entry| match entry {
                Entry::File(file) => Some(file.name.as_str()),
                Entry::Reply(_) => Some("answer"),
                Entry::Took { .. } => Some("took"),
                _ => None,
            })
            .collect();
        assert_eq!(kinds, ["photo.png", "answer", "plan.pdf", "took"]);
    });
}

/// The names of the files the record has a line for, each with its size.
fn listed(sidebar: &Sidebar) -> Vec<(String, u64)> {
    let file = |entry: &Entry| match entry {
        Entry::File(file) => Some((file.name.clone(), file.bytes)),
        _ => None,
    };
    sidebar.transcript.iter().filter_map(file).collect()
}

#[test]
fn a_file_made_anew_stays_where_it_stood_in_the_run_and_a_later_run_tells_of_it_again() {
    in_a_panel(|sidebar, cx| {
        let files = files(sidebar);
        begin(sidebar, cx);
        for words in ["one", "two and three"] {
            let file = made(&files, "report.txt", words, "");
            show(sidebar, Change::File { file }, cx);
            let file = made(&files, "table.csv", "a,b", "");
            show(sidebar, Change::File { file }, cx);
        }
        assert_eq!(
            listed(sidebar),
            [("report.txt".into(), 13), ("table.csv".into(), 3)]
        );
        show(sidebar, finished("Both are done."), cx);
        begin(sidebar, cx);
        let file = made(&files, "report.txt", "four", "");
        show(sidebar, Change::File { file }, cx);
        let all = [
            ("report.txt".into(), 13),
            ("table.csv".into(), 3),
            ("report.txt".into(), 4),
        ];
        assert_eq!(listed(sidebar), all);
    });
}

#[test]
fn the_files_of_a_chat_are_found_where_they_are_now() {
    let home = tempfile::tempdir().unwrap();
    let (before, after) = (home.path().join("before"), home.path().join("after"));
    let id = in_a_panel(|sidebar, cx| {
        sidebar.keep_in(Some(before.clone()));
        let files = files(sidebar);
        let given = home.path().join("notes.txt");
        fs::write(&given, "words").unwrap();
        let taken = files.take(&[Handed::File(given)]).unwrap();
        let taken = [taken[0].file.clone()];
        let change = Change::given(&taken, &files, "Read the notes").unwrap();
        show(sidebar, change, cx);
        begin(sidebar, cx);
        // What a part of a task made stands in a folder of the part's own.
        for name in ["report.txt", "lost.txt", "North shop/report.txt"] {
            let file = made(&files, name, "words", "The answer in short");
            show(sidebar, Change::File { file }, cx);
        }
        show(sidebar, finished("Done."), cx);
        fs::remove_file(files.folder().join("lost.txt")).unwrap();
        sidebar.chat_id.clone().unwrap()
    });
    // The profile stands elsewhere now.
    fs::rename(&before, &after).unwrap();
    in_a_panel(|sidebar, _| {
        sidebar.keep_in(Some(after.clone()));
        sidebar.restore_chat(&id);
        let folder = after.join(&id);
        let Entry::Given { files, alone } = &sidebar.transcript[0] else {
            panic!("the files come before the words");
        };
        assert!(!alone);
        assert_eq!(files[0].path, folder.join("notes.txt"));
        let paths = sidebar.transcript.iter().filter_map(|entry| match entry {
            Entry::File(file) => Some((file.path.clone(), file.note.as_str())),
            _ => None,
        });
        let paths: Vec<_> = paths.collect();
        // One that is gone has no place: its card says so.
        let note = "The answer in short";
        let place = |name: &str| (folder.join(name), note);
        let gone = (PathBuf::new(), note);
        let found = [place("report.txt"), gone, place("North shop/report.txt")];
        assert_eq!(paths, found);
    });
}

#[test]
fn a_name_never_leads_out_of_the_chats_folder() {
    let home = tempfile::tempdir().unwrap();
    fs::write(home.path().join("secret.txt"), "x").unwrap();
    in_a_panel(|sidebar, _| {
        sidebar.keep_in(Some(home.path().join("chats")));
        let files = files(sidebar);
        files.write("own.txt", b"x", Origin::Made, "").unwrap();
        let named = |name: &str| {
            let path = home.path().join("secret.txt");
            Entry::File(MadeFile {
                name: name.into(),
                path,
                ..MadeFile::default()
            })
        };
        let out = home.path().join("secret.txt");
        let names = [
            "own.txt",
            "../../secret.txt",
            "own/../../../secret.txt",
            out.to_str().unwrap(),
            "..",
            ".",
            "",
        ];
        sidebar.transcript = names.map(named).to_vec();
        sidebar.find_files();
        let found = |entry: &Entry| match entry {
            Entry::File(file) => file.path.clone(),
            _ => unreachable!(),
        };
        let found: Vec<_> = sidebar.transcript.iter().map(found).collect();
        assert_eq!(found[0], files.folder().join("own.txt"));
        assert!(
            found[1..].iter().all(|path| path.as_os_str().is_empty()),
            "{found:?}"
        );
    });
}

#[test]
fn files_are_kept_as_lines_that_an_older_build_can_show() {
    let file = |name: &str| MadeFile {
        name: name.into(),
        path: PathBuf::from("/chats/1").join(name),
        called: "PDF".into(),
        media: "application/pdf".into(),
        bytes: 1200,
        note: "The answer in short".into(),
    };
    let given = Entry::Given {
        files: vec![file("a.pdf"), file("b.pdf")],
        alone: true,
    };
    let shape = |file: &str| {
        json!({"name": file, "path": format!("/chats/1/{file}"), "called": "PDF",
               "media": "application/pdf", "bytes": 1200, "note": "The answer in short"})
    };
    let entries = [
        (
            given,
            json!({"t": "activity", "text": "a.pdf, b.pdf",
            "files": {"given": {"files": [shape("a.pdf"), shape("b.pdf")], "alone": true}}}),
        ),
        (
            Entry::File(file("c.pdf")),
            json!({"t": "activity", "text": "c.pdf",
            "files": {"made": shape("c.pdf")}}),
        ),
    ];
    for (entry, written) in entries {
        let kept = entry.kept().expect("the chat keeps it");
        assert_eq!(serde_json::to_value(&kept).unwrap(), written);
        let again: Kept = serde_json::from_value(written).unwrap();
        let (Entry::Given { .. } | Entry::File(_)) = again.clone().entry() else {
            panic!("the files are read as files");
        };
        assert_eq!(again.entry().kept(), Some(kept));
    }
    // What this build does not know of them leaves their names.
    for files in [
        json!({"folder": {}}),
        json!(7),
        json!({"made": {"name": 7}}),
        Value::Null,
    ] {
        let kept = json!({"t": "activity", "text": "c.pdf", "files": files});
        let entry = serde_json::from_value::<Kept>(kept).unwrap().entry();
        assert!(matches!(&entry, Entry::Activity(text) if text == "c.pdf"));
    }
}

#[test]
fn the_text_of_a_chat_names_its_files() {
    in_a_panel(|sidebar, cx| {
        let files = files(sidebar);
        let file = made(&files, "report.txt", "words", "");
        let given = Change::Given {
            files: vec![
                file.clone(),
                MadeFile {
                    name: "b.pdf".into(),
                    ..MadeFile::default()
                },
            ],
            alone: false,
        };
        show(sidebar, given, cx);
        begin(sidebar, cx);
        show(sidebar, Change::File { file }, cx);
        let text = sidebar.conversation_text();
        assert!(
            text.contains("**Files:** report.txt, b.pdf\n\n**You:** Find a desk lamp"),
            "{text}"
        );
        assert!(text.contains("- Made the file report.txt"), "{text}");
    });
}

#[test]
fn a_tab_that_shows_a_file_stays_with_the_chat_and_no_run_begins_in_it() {
    let mut tabs = browser_core::Tabs::default();
    let (page, file) = (
        tabs.open("https://example.com".into()),
        tabs.open("file:///a.pdf".into()),
    );
    in_a_panel(|sidebar, _| {
        sidebar.follow_tab(page);
        let chat = sidebar.serial();
        sidebar.shows_beside(file);
        sidebar.shows_beside(file);
        assert!(
            !sidebar.follow_tab(file),
            "the chat on screen is the file's too"
        );
        assert_eq!(sidebar.serial(), chat);
        assert_eq!(sidebar.belongs, [file, page]);
    });
}
