use rusqlite::Connection;

use super::discover::firefox_label;
use super::*;

fn places(folder: &Path) -> PathBuf {
    let path = folder.join("places.sqlite");
    let db = Connection::open(&path).unwrap();
    db.execute_batch(
        "CREATE TABLE moz_places (id INTEGER PRIMARY KEY, url TEXT, title TEXT, last_visit_date INTEGER, hidden INTEGER DEFAULT 0);
             CREATE TABLE moz_bookmarks (id INTEGER PRIMARY KEY, type INTEGER, fk INTEGER, parent INTEGER, position INTEGER, title TEXT);
             INSERT INTO moz_places VALUES (1, 'https://a.example/', 'A page', 200, 0);
             INSERT INTO moz_places VALUES (2, 'https://b.example/', 'B page', 100, 0);
             INSERT INTO moz_places VALUES (3, 'place:sort=8', 'Recent', NULL, 0);
             INSERT INTO moz_places VALUES (4, 'https://never.example/', 'Never visited', NULL, 0);
             INSERT INTO moz_places VALUES (5, 'https://hidden.example/', 'Frame', 300, 1);
             INSERT INTO moz_bookmarks VALUES (10, 2, NULL, 1, 0, 'Toolbar');
             INSERT INTO moz_bookmarks VALUES (11, 1, 2, 10, 1, NULL);
             INSERT INTO moz_bookmarks VALUES (12, 1, 1, 10, 0, 'Renamed A');
             INSERT INTO moz_bookmarks VALUES (13, 1, 3, 10, 2, 'Smart');",
    )
    .unwrap();
    path
}

fn pairs(links: &[Link]) -> Vec<(String, String)> {
    links
        .iter()
        .map(|link| (link.title.clone(), link.url.clone()))
        .collect()
}

#[test]
fn firefox_bookmarks_and_history_come_from_places() {
    let folder = tempfile::tempdir().unwrap();
    let path = places(folder.path());
    let source = Source::from_file(path);
    let imported = source.read(true, true);
    assert!(imported.errors.is_empty(), "{:?}", imported.errors);
    // A database without Firefox's fixed folders: its folders stand at the top.
    let [Bookmark::Folder { title, pages, .. }] = imported.bookmarks.as_slice() else {
        panic!("one folder");
    };
    assert_eq!(title, "Toolbar");
    assert_eq!(
        pairs(pages),
        [
            ("Renamed A".to_owned(), "https://a.example/".to_owned()),
            ("B page".into(), "https://b.example/".into()),
        ]
    );
    assert_eq!(
        pairs(&imported.history),
        [
            ("A page".to_owned(), "https://a.example/".to_owned()),
            ("B page".into(), "https://b.example/".into()),
        ]
    );
}

#[test]
fn a_database_another_program_locks_is_still_read() {
    let folder = tempfile::tempdir().unwrap();
    let path = places(folder.path());
    let holder = Connection::open(&path).unwrap();
    holder
        .execute_batch("PRAGMA locking_mode = EXCLUSIVE; BEGIN EXCLUSIVE;")
        .unwrap();
    let history = read_history(&path, Format::Firefox).unwrap();
    assert_eq!(history.len(), 2);
    drop(holder);
}

#[test]
fn firefox_profiles_are_named_after_their_folder() {
    assert_eq!(firefox_label("a1b2c3d4.default-release"), "default-release");
    assert_eq!(firefox_label("plain"), "plain");
}
