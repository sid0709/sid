//! The folder of a chat's files: made with the first of them, found again with the chat, and gone with a window that keeps
//! nothing.

mod cards;
mod handing;
mod record;

use std::{fs, path::Path};

use sid_harness::work::{Origin, Workspace};

use super::{super::entry::tests::in_a_panel, *};
use crate::sidebar::Entry;

/// What is in a folder, by name; none for one that is not there.
fn names(folder: &Path) -> Vec<String> {
    let mut names: Vec<String> = fs::read_dir(folder)
        .into_iter()
        .flatten()
        .map(|entry| entry.unwrap().file_name().into_string().unwrap())
        .collect();
    names.sort();
    names
}

fn files(sidebar: &mut Sidebar) -> Workspace {
    sidebar.keep_files();
    sidebar.chat.workspace().expect("the chat has a folder")
}

#[test]
fn a_chats_files_stand_beside_it_and_come_back_with_it() {
    let home = tempfile::tempdir().unwrap();
    let chats = home.path().join("agent-chats");
    in_a_panel(|sidebar, _| {
        sidebar.keep_in(Some(chats.clone()));
        let first = files(sidebar);
        assert!(!chats.exists(), "no folder is made before there is a file");
        let given = home.path().join("notes.txt");
        fs::write(&given, "words").unwrap();
        first.give(&given).unwrap();
        // The folder it has is the one it goes on with.
        assert_eq!(files(sidebar).files(), first.files());
        sidebar.append(Entry::User("Read the notes".into()));
        let id = sidebar.chat_id.clone().unwrap();
        assert_eq!(names(&chats), [id.clone(), format!("{id}.json")]);
        assert_eq!(
            first.path("notes.txt"),
            Some(chats.join(&id).join("notes.txt"))
        );

        // Another chat has another folder, which nobody makes for a chat with no file.
        sidebar.new_chat();
        assert_ne!(files(sidebar).folder(), first.folder());
        sidebar.append(Entry::User("And something else".into()));
        assert_eq!(names(&chats).len(), 3);

        sidebar.restore_chat(&id);
        let again = sidebar
            .chat
            .workspace()
            .expect("the chat has its folder at once");
        assert_eq!(again.files(), first.files());
        assert_eq!(again.files()[0].origin, Origin::Given);
    });
    // And after Sid was closed.
    in_a_panel(|sidebar, _| {
        sidebar.keep_in(Some(chats.clone()));
        let kept = sidebar
            .history
            .iter()
            .find(|chat| chat.title == "Read the notes");
        let id = kept.expect("the chat is on the list").id.clone();
        sidebar.restore_chat(&id);
        assert_eq!(
            sidebar.chat.workspace().unwrap().files()[0].name,
            "notes.txt"
        );
    });
}

#[test]
fn a_window_that_keeps_nothing_leaves_no_file_when_it_closes() {
    in_a_panel(|sidebar, _| {
        assert!(
            sidebar.passing.is_none(),
            "nothing is made for a window with no file"
        );
        let first = files(sidebar);
        first.write("page.png", b"x", Origin::Picture, "").unwrap();
        sidebar.append(Entry::User("Picture the page".into()));
        sidebar.new_chat();
        let second = files(sidebar);
        second.write("table.csv", b"a,b", Origin::Made, "").unwrap();
        let home = first.folder().parent().unwrap().to_owned();
        assert_eq!(second.folder().parent(), Some(home.as_path()));
        assert_eq!(names(&home).len(), 2);
        assert!(home.starts_with(std::env::temp_dir()));
        sidebar.forget_files();
        assert!(!home.exists());
    });
    // A window that goes without closing first, as one that never was shown, leaves nothing either.
    let home = in_a_panel(|sidebar, _| {
        let files = files(sidebar);
        files.write("a.txt", b"a", Origin::Made, "").unwrap();
        files.folder().parent().unwrap().to_owned()
    });
    assert!(!home.exists());
}
