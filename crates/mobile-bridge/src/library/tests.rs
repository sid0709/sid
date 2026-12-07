use browser_core::Bookmark;

use super::*;

fn library_in(folder: &Path) -> MobileLibrary {
    MobileLibrary::new(folder.join("library.json").to_string_lossy().into_owned())
}

fn addresses(library: &MobileLibrary) -> Vec<String> {
    library
        .history(String::new(), 0, 100)
        .into_iter()
        .map(|visit| visit.address)
        .collect()
}

#[test]
fn bookmarks_toggle_and_survive_a_restart() {
    let folder = tempfile::tempdir().unwrap();
    let library = library_in(folder.path());
    assert!(library.toggle_bookmark("Example".into(), "https://example.org/".into()));
    assert!(library.is_bookmarked("https://example.org/".into()));

    let reopened = library_in(folder.path());
    let bookmarks = reopened.bookmarks();
    assert_eq!(bookmarks.len(), 1);
    assert_eq!(bookmarks[0].address, "https://example.org/");
    assert!(bookmarks[0].folder.is_none());
    assert!(reopened.toggle_bookmark("Example".into(), "https://example.org/".into()));
    assert!(reopened.bookmarks().is_empty());
}

#[test]
fn pages_in_folders_inside_folders_are_listed_under_the_full_folder_name() {
    let folder = tempfile::tempdir().unwrap();
    let profile = Profile {
        bookmarks: vec![
            Bookmark::Page(Link::new("Top", "https://top.example/")),
            Bookmark::Folder {
                title: "Work".into(),
                pages: vec![Link::new("Plan", "https://plan.example/")],
                folders: vec![Bookmark::Folder {
                    title: "Notes".into(),
                    pages: vec![Link::new("Deep", "https://deep.example/")],
                    folders: Vec::new(),
                }],
            },
        ],
        ..Profile::default()
    };
    profile.save(&folder.path().join("library.json")).unwrap();

    let listed: Vec<_> = library_in(folder.path())
        .bookmarks()
        .into_iter()
        .map(|page| (page.address, page.folder))
        .collect();
    assert_eq!(
        listed,
        [
            ("https://top.example/".to_owned(), None),
            ("https://plan.example/".to_owned(), Some("Work".to_owned())),
            (
                "https://deep.example/".to_owned(),
                Some("Work › Notes".to_owned())
            ),
        ]
    );
}

#[test]
fn visits_are_newest_first_and_blank_pages_are_skipped() {
    let folder = tempfile::tempdir().unwrap();
    let library = library_in(folder.path());
    assert!(library.record_visit("First".into(), "https://a.example/".into()));
    assert!(library.record_visit("Second".into(), "https://b.example/".into()));
    assert!(!library.record_visit("New tab".into(), "about:blank".into()));
    let history = library.history(String::new(), 0, 10);
    assert_eq!(history[0].address, "https://b.example/");
    assert!(history[0].visited_at.is_some());
    assert_eq!(library.history_count(), 2);

    assert!(library.remove_visit("https://a.example/".into()));
    assert!(!library.remove_visit("https://a.example/".into()));
    assert_eq!(library.history_count(), 1);
    library.clear_history(None);
    assert!(library.history(String::new(), 0, 10).is_empty());
}

#[test]
fn history_is_searched_by_every_word_and_read_a_page_at_a_time() {
    let folder = tempfile::tempdir().unwrap();
    let library = library_in(folder.path());
    library.record_visit("Rust book".into(), "https://doc.rust-lang.org/book/".into());
    library.record_visit("Korean news".into(), "https://news.example.kr/".into());
    library.record_visit("Rust forum".into(), "https://users.rust-lang.org/".into());
    let found = |query: &str| -> Vec<String> {
        library
            .history(query.into(), 0, 10)
            .into_iter()
            .map(|visit| visit.title)
            .collect()
    };
    assert_eq!(found("rust"), ["Rust forum", "Rust book"]);
    assert_eq!(found("RUST book"), ["Rust book"]);
    assert_eq!(found("rust-lang.org forum"), ["Rust forum"]);
    assert_eq!(found("news kr"), ["Korean news"]);
    assert!(found("nothing here").is_empty());
    assert_eq!(library.history(String::new(), 1, 1)[0].title, "Korean news");
    assert!(library.history(String::new(), 5, 1).is_empty());
}

#[test]
fn a_visit_gets_its_title_when_the_page_sets_one_later() {
    let folder = tempfile::tempdir().unwrap();
    let library = library_in(folder.path());
    library.record_visit(String::new(), "https://late.example/".into());
    assert!(library.retitle_visit("Late title".into(), "https://late.example/".into()));
    assert!(!library.retitle_visit("Late title".into(), "https://late.example/".into()));
    assert!(!library.retitle_visit("Other".into(), "https://unknown.example/".into()));
    assert_eq!(library.history(String::new(), 0, 1)[0].title, "Late title");
}

#[test]
fn history_survives_a_restart_and_a_removed_visit_stays_removed() {
    let folder = tempfile::tempdir().unwrap();
    let library = library_in(folder.path());
    for address in [
        "https://a.example/",
        "https://b.example/",
        "https://c.example/",
    ] {
        assert!(library.record_visit(address.into(), address.into()));
    }
    let lines = || {
        fs::read_to_string(folder.path().join("history.jsonl"))
            .unwrap()
            .lines()
            .count()
    };
    assert_eq!(lines(), 3, "each visit is a line of the history file");

    assert!(library.remove_visit("https://b.example/".into()));
    let expected = ["https://c.example/", "https://a.example/"];
    assert_eq!(addresses(&library), expected);
    assert_eq!(addresses(&library_in(folder.path())), expected);

    library.clear_history(None);
    assert!(addresses(&library_in(folder.path())).is_empty());
}

#[test]
fn history_can_be_cleared_from_a_time_on() {
    let folder = tempfile::tempdir().unwrap();
    let library = library_in(folder.path());
    library.record_visit("Old".into(), "https://old.example/".into());
    library.edit(|profile| {
        profile.history[0].visited_at = Some(1_000);
        ((), true)
    });
    library.record_visit("New".into(), "https://new.example/".into());
    library.clear_history(Some(2_000));
    assert_eq!(addresses(&library), ["https://old.example/"]);
}

#[test]
fn unreadable_library_is_kept_aside_instead_of_overwritten() {
    let folder = tempfile::tempdir().unwrap();
    let path = folder.path().join("library.json");
    fs::write(&path, "{ not json").unwrap();
    let library = library_in(folder.path());
    assert_eq!(library.history_count(), 0);
    assert!(folder.path().join("library.json.unreadable").exists());
    assert!(!path.exists());
}

#[test]
fn the_reading_list_keeps_new_pages_first_and_survives_a_restart() {
    let folder = tempfile::tempdir().unwrap();
    let library = library_in(folder.path());
    assert!(library.add_to_reading_list("One".into(), "https://one.example/".into()));
    assert!(library.add_to_reading_list("Two".into(), "https://two.example/".into()));
    assert!(!library.add_to_reading_list("Two".into(), "https://two.example/".into()));
    assert!(!library.add_to_reading_list("Blank".into(), "about:blank".into()));
    assert!(!library.add_to_reading_list("Script".into(), "javascript:1".into()));
    let reopened = library_in(folder.path());
    let titles: Vec<_> = reopened
        .reading_list()
        .into_iter()
        .map(|page| page.title)
        .collect();
    assert_eq!(titles, ["Two", "One"]);
    assert!(reopened.is_in_reading_list("https://one.example/".into()));
    assert!(reopened.remove_from_reading_list("https://one.example/".into()));
    assert!(!reopened.remove_from_reading_list("https://one.example/".into()));
    reopened.clear_reading_list();
    assert!(library_in(folder.path()).reading_list().is_empty());
}

#[test]
fn the_new_tab_page_lists_pins_then_bookmarks_then_visits_one_a_site() {
    let folder = tempfile::tempdir().unwrap();
    let library = library_in(folder.path());
    library.record_visit("Visited".into(), "https://visited.example/a".into());
    library.record_visit(
        "Visited again".into(),
        "https://www.visited.example/b".into(),
    );
    library.record_visit("News".into(), "https://news.example/".into());
    library.toggle_bookmark("Marked".into(), "https://marked.example/".into());
    assert!(library.add_shortcut("Pinned".into(), "https://pinned.example/".into()));
    assert!(!library.add_shortcut("Pinned".into(), "https://pinned.example/".into()));
    assert!(!library.add_shortcut("Blank".into(), "about:blank".into()));

    let titles = |limit: u32| -> Vec<String> {
        library
            .top_sites(limit)
            .into_iter()
            .map(|site| site.title)
            .collect()
    };
    assert_eq!(titles(10), ["Pinned", "Marked", "News", "Visited again"]);
    assert_eq!(titles(2), ["Pinned", "Marked"]);
    assert!(library.remove_shortcut("https://pinned.example/".into()));
    assert!(!library.remove_shortcut("https://pinned.example/".into()));
    assert_eq!(library_in(folder.path()).shortcuts().len(), 0);
}

#[test]
fn a_decision_about_a_permission_is_kept_by_site_and_never_allows_a_private_tab() {
    let folder = tempfile::tempdir().unwrap();
    let library = library_in(folder.path());
    let state = |library: &MobileLibrary, address: &str, private| {
        library.permission_state(address.into(), MobilePermission::Camera, private)
    };
    assert_eq!(
        state(&library, "https://meet.example/room", false),
        MobilePermissionState::Ask
    );
    library.set_permission_state(
        "https://meet.example/room".into(),
        MobilePermission::Camera,
        MobilePermissionState::Allow,
    );
    library.set_permission_state(
        "https://other.example/".into(),
        MobilePermission::Location,
        MobilePermissionState::Block,
    );
    let reopened = library_in(folder.path());
    assert_eq!(
        state(&reopened, "https://meet.example/other", false),
        MobilePermissionState::Allow
    );
    assert_eq!(
        state(&reopened, "https://meet.example/other", true),
        MobilePermissionState::Ask
    );
    assert_eq!(
        state(&reopened, "http://meet.example/", false),
        MobilePermissionState::Ask,
        "another origin"
    );
    assert_eq!(
        reopened.permission_state(
            "https://other.example/".into(),
            MobilePermission::Location,
            true
        ),
        MobilePermissionState::Block,
        "a refusal holds in a private tab too"
    );
    assert_eq!(reopened.site_permissions().len(), 2);

    reopened.set_permission_state(
        "https://meet.example/".into(),
        MobilePermission::Camera,
        MobilePermissionState::Ask,
    );
    assert_eq!(
        state(&reopened, "https://meet.example/", false),
        MobilePermissionState::Ask
    );
    reopened.reset_site_permissions();
    assert!(reopened.site_permissions().is_empty());
    assert!(library_in(folder.path()).site_permissions().is_empty());
}
