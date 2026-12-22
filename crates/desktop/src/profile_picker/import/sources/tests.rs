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

#[test]
fn chromium_history_keeps_its_visit_times_and_leaves_hidden_pages_out() {
    let folder = tempfile::tempdir().unwrap();
    let db = Connection::open(folder.path().join("History")).unwrap();
    // 2024-01-01 00:00:00 UTC in Chromium's clock: microseconds since 1601.
    let new_year = (1_704_067_200_i64 + 11_644_473_600) * 1_000_000;
    db.execute_batch(&format!(
        "CREATE TABLE urls (id INTEGER PRIMARY KEY, url TEXT, title TEXT, visit_count INTEGER, typed_count INTEGER, last_visit_time INTEGER, hidden INTEGER DEFAULT 0);
         INSERT INTO urls VALUES (1, 'https://old.example/', 'Old', 1, 0, {}, 0);
         INSERT INTO urls VALUES (2, 'https://new.example/', NULL, 3, 1, {new_year}, 0);
         INSERT INTO urls VALUES (3, 'https://frame.example/', 'Frame', 1, 0, {new_year}, 1);",
        new_year - 86_400 * 1_000_000
    ))
    .unwrap();
    drop(db);
    let source = chromium_profile("Chrome", folder.path().to_path_buf()).unwrap();
    let imported = source.read(false, true);
    assert!(imported.errors.is_empty(), "{:?}", imported.errors);
    let visits: Vec<_> = imported
        .history
        .iter()
        .map(|link| (link.url.as_str(), link.visited_at))
        .collect();
    assert_eq!(
        visits,
        [
            ("https://new.example/", Some(1_704_067_200)),
            ("https://old.example/", Some(1_704_067_200 - 86_400)),
        ]
    );
}

#[test]
fn visit_times_of_each_browser_become_seconds_since_1970() {
    use database::visit_seconds;
    assert_eq!(
        visit_seconds(Format::Chromium, 13_348_540_800_000_000),
        Some(1_704_067_200)
    );
    assert_eq!(
        visit_seconds(Format::Firefox, 1_704_067_200_000_000),
        Some(1_704_067_200)
    );
    assert_eq!(visit_seconds(Format::Safari, 725_760_000), Some(1_704_067_200));
    assert_eq!(visit_seconds(Format::Chromium, 0), None);
    assert_eq!(visit_seconds(Format::Arc, 5), None);
}

#[test]
fn chromium_bookmarks_bring_their_icons() {
    let folder = tempfile::tempdir().unwrap();
    let bookmarks = folder.path().join("Bookmarks");
    std::fs::write(
        &bookmarks,
        r#"{"roots":{"bookmark_bar":{"type":"folder","name":"Bar","children":[
            {"type":"url","name":"Opened","url":"https://opened.example/page"},
            {"type":"folder","name":"Inside","children":[
                {"type":"url","name":"Never opened","url":"https://site.example/never"},
                {"type":"url","name":"No icon","url":"https://bare.example/"}]}]}}}"#,
    )
    .unwrap();
    let db = Connection::open(folder.path().join("Favicons")).unwrap();
    db.execute_batch(
        "CREATE TABLE icon_mapping (id INTEGER PRIMARY KEY, page_url TEXT, icon_id INTEGER);
         CREATE TABLE favicon_bitmaps (id INTEGER PRIMARY KEY, icon_id INTEGER, image_data BLOB, width INTEGER, height INTEGER);
         INSERT INTO icon_mapping VALUES (1, 'https://opened.example/page', 1);
         INSERT INTO icon_mapping VALUES (2, 'https://site.example/a/long/way/in', 3);
         INSERT INTO icon_mapping VALUES (3, 'https://site.example/', 2);
         INSERT INTO icon_mapping VALUES (4, 'https://site.example.other/', 3);
         INSERT INTO favicon_bitmaps VALUES (1, 1, x'10', 16, 16);
         INSERT INTO favicon_bitmaps VALUES (2, 1, x'32', 32, 32);
         INSERT INTO favicon_bitmaps VALUES (3, 2, x'22', 16, 16);
         INSERT INTO favicon_bitmaps VALUES (4, 3, x'33', 32, 32);",
    )
    .unwrap();
    drop(db);

    let imported = Source::from_file(bookmarks.clone()).read(true, false);
    assert!(imported.errors.is_empty(), "{:?}", imported.errors);
    // The page's own, at 32 px; else that of the site's page with the shortest address; and
    // none where the browser has none.
    assert_eq!(
        imported.icons,
        [
            ("https://opened.example/page".to_owned(), vec![0x32]),
            ("https://site.example/never".into(), vec![0x22]),
        ]
    );
    // Bookmarks that are not taken take no icons.
    assert!(
        Source::from_file(bookmarks)
            .read(false, false)
            .icons
            .is_empty()
    );
}
