use std::path::Path;

use super::*;

fn library_in(folder: &Path) -> MobileLibrary {
    MobileLibrary::new(folder.join("library.json").to_string_lossy().into_owned())
}

fn place(folder: &[u32], index: u32) -> MobilePlace {
    MobilePlace {
        folder: folder.to_vec(),
        index,
    }
}

fn names(entries: &[MobileBookmarkEntry]) -> Vec<String> {
    entries
        .iter()
        .map(|entry| {
            if entry.is_folder {
                format!("[{}] {}", entry.page_count, entry.title)
            } else {
                entry.title.clone()
            }
        })
        .collect()
}

#[test]
fn folders_are_made_listed_renamed_and_removed_with_their_pages() {
    let folder = tempfile::tempdir().unwrap();
    let library = library_in(folder.path());
    assert!(library.add_bookmark_folder(vec![], "Work".into()));
    assert!(library.add_bookmark_folder(vec![0], "Notes".into()));
    assert!(!library.add_bookmark_folder(vec![7], "Nowhere".into()));
    assert!(!library.add_bookmark_folder(vec![], "  ".into()));
    assert!(library.add_bookmark("Plan".into(), "https://plan.example/".into(), vec![0]));
    assert!(library.add_bookmark("Deep".into(), "https://deep.example/".into(), vec![0, 0]));
    assert!(library.add_bookmark("Top".into(), "https://top.example/".into(), vec![]));
    assert!(
        !library.add_bookmark("Again".into(), "https://top.example/".into(), vec![]),
        "saved already"
    );
    assert!(!library.add_bookmark("Blank".into(), "about:blank".into(), vec![]));
    assert!(!library.add_bookmark("Lost".into(), "https://lost.example/".into(), vec![9]));

    assert_eq!(
        names(&library.bookmark_entries(vec![])),
        ["[2] Work", "Top"]
    );
    assert_eq!(
        names(&library.bookmark_entries(vec![0])),
        ["[1] Notes", "Plan"]
    );
    assert_eq!(names(&library.bookmark_entries(vec![0, 0])), ["Deep"]);
    assert!(library.bookmark_entries(vec![5]).is_empty());
    let entries = library.bookmark_entries(vec![0]);
    assert_eq!(
        entries[0].path,
        [0, 0],
        "a folder entry carries its own path"
    );
    assert_eq!(
        entries[1].path,
        [0],
        "a page entry carries the folder it is in"
    );
    assert_eq!(
        library.bookmark_folder_name(vec![0, 0]).as_deref(),
        Some("Notes")
    );
    assert_eq!(library.bookmark_folder_name(vec![]), None);
    let folders: Vec<_> = library
        .bookmark_folders()
        .into_iter()
        .map(|folder| folder.name)
        .collect();
    assert_eq!(folders, ["Work", "Work › Notes"]);

    assert!(library.rename_bookmark_folder(vec![0, 0], "Ideas".into()));
    assert_eq!(
        library.bookmark_folder_name(vec![0, 0]).as_deref(),
        Some("Ideas")
    );
    let reopened = library_in(folder.path());
    assert_eq!(
        names(&reopened.bookmark_entries(vec![0])),
        ["[1] Ideas", "Plan"]
    );

    assert!(reopened.remove_bookmark_folder(vec![0]));
    assert!(!reopened.is_bookmarked("https://deep.example/".into()));
    assert!(!reopened.remove_bookmark_folder(vec![]));
    assert_eq!(names(&reopened.bookmark_entries(vec![])), ["Top"]);
}

#[test]
fn a_page_is_found_edited_moved_and_removed_by_its_place() {
    let folder = tempfile::tempdir().unwrap();
    let library = library_in(folder.path());
    library.add_bookmark_folder(vec![], "Work".into());
    library.add_bookmark("One".into(), "https://one.example/".into(), vec![]);
    library.add_bookmark("Two".into(), "https://two.example/".into(), vec![0]);
    let found = library
        .find_bookmark("https://two.example/".into())
        .unwrap();
    assert_eq!(found.folder.as_deref(), Some("Work"));
    assert_eq!(found.place, place(&[0], 0));
    let top = library
        .find_bookmark("https://one.example/".into())
        .unwrap();
    assert_eq!(
        top.place,
        place(&[], 1),
        "the folder is the first bookmark, the page the second"
    );

    assert!(library.edit_bookmark(
        top.place.clone(),
        "First".into(),
        "https://first.example/x".into()
    ));
    assert!(!library.edit_bookmark(top.place.clone(), "Bad".into(), "javascript:1".into()));
    assert!(!library.edit_bookmark(
        place(&[], 0),
        "A folder".into(),
        "https://f.example/".into()
    ));
    assert!(library.is_bookmarked("https://first.example/x".into()));
    assert!(!library.is_bookmarked("https://one.example/".into()));

    assert!(library.move_bookmark(place(&[], 1), vec![0]));
    assert_eq!(names(&library.bookmark_entries(vec![0])), ["Two", "First"]);
    assert!(library.move_bookmark(place(&[0], 0), vec![]));
    assert_eq!(
        names(&library.bookmark_entries(vec![])),
        ["[1] Work", "Two"]
    );
    assert!(!library.move_bookmark(place(&[0], 9), vec![]));

    assert!(library.remove_bookmark(place(&[], 1)));
    assert!(!library.remove_bookmark(place(&[], 1)));
    assert!(
        !library.remove_bookmark(place(&[], 0)),
        "a folder is not a page"
    );
    assert!(library.remove_bookmark(place(&[0], 0)));
    assert!(library.bookmarks().is_empty());
}

#[test]
fn the_flat_list_names_the_folder_in_full_and_is_searched_by_words() {
    let folder = tempfile::tempdir().unwrap();
    let library = library_in(folder.path());
    library.add_bookmark_folder(vec![], "Work".into());
    library.add_bookmark_folder(vec![0], "Notes".into());
    library.add_bookmark(
        "Deep notes".into(),
        "https://deep.example/".into(),
        vec![0, 0],
    );
    library.add_bookmark("Mail".into(), "https://mail.example/".into(), vec![]);
    let listed: Vec<_> = library
        .bookmarks()
        .into_iter()
        .map(|page| (page.address, page.folder))
        .collect();
    assert_eq!(
        listed,
        [
            ("https://mail.example/".to_owned(), None),
            (
                "https://deep.example/".to_owned(),
                Some("Work › Notes".to_owned())
            ),
        ]
    );
    assert_eq!(
        library.search_bookmarks("work".into()).len(),
        1,
        "the folder's name counts"
    );
    assert_eq!(library.search_bookmarks("DEEP notes".into()).len(), 1);
    assert_eq!(
        library.search_bookmarks("mail.example".into())[0].title,
        "Mail"
    );
    assert!(library.search_bookmarks("nothing".into()).is_empty());
    assert_eq!(library.search_bookmarks(String::new()).len(), 2);
}

#[test]
fn the_star_toggles_a_page_at_the_top() {
    let folder = tempfile::tempdir().unwrap();
    let library = library_in(folder.path());
    assert!(library.toggle_bookmark("Example".into(), "https://example.org".into()));
    assert!(library.is_bookmarked("https://example.org/".into()));
    assert!(!library.toggle_bookmark("Start".into(), "about:blank".into()));
    assert!(!library.toggle_bookmark("Script".into(), "javascript:1".into()));
    assert!(library.toggle_bookmark("Example".into(), "https://example.org".into()));
    assert!(library.bookmarks().is_empty());
}

#[test]
fn an_export_comes_back_through_an_import_into_a_folder_of_its_own() {
    let from = tempfile::tempdir().unwrap();
    let source = library_in(from.path());
    source.add_bookmark_folder(vec![], "Work".into());
    source.add_bookmark_folder(vec![0], "Notes".into());
    source.add_bookmark(
        "A & B".into(),
        "https://a.example/?x=1&y=2".into(),
        vec![0, 0],
    );
    source.add_bookmark("Top".into(), "https://top.example/".into(), vec![]);
    let html = source.export_bookmarks_html();
    assert!(html.starts_with("<!DOCTYPE NETSCAPE-Bookmark-file-1>"));

    let to = tempfile::tempdir().unwrap();
    let target = library_in(to.path());
    target.add_bookmark("Top".into(), "https://top.example/".into(), vec![]);
    let result = target.import_bookmarks_html(html.clone(), "Imported from a file".into());
    assert_eq!(
        (result.found, result.added),
        (2, 1),
        "a saved page is not added again"
    );
    let folders: Vec<_> = target
        .bookmark_folders()
        .into_iter()
        .map(|folder| folder.name)
        .collect();
    assert_eq!(
        folders,
        [
            "Imported from a file",
            "Imported from a file › Work",
            "Imported from a file › Work › Notes"
        ]
    );
    let page = target
        .find_bookmark("https://a.example/?x=1&y=2".into())
        .unwrap();
    assert_eq!(page.title, "A & B");
    // The import was saved.
    assert!(library_in(to.path()).is_bookmarked("https://a.example/?x=1&y=2".into()));
    // The same file again adds nothing.
    assert_eq!(target.import_bookmarks_html(html, String::new()).added, 0);
}

#[test]
fn a_file_that_is_no_bookmarks_file_changes_nothing() {
    let folder = tempfile::tempdir().unwrap();
    let library = library_in(folder.path());
    let result =
        library.import_bookmarks_html("<html><body>Hi</body></html>".into(), "x".into());
    assert_eq!((result.found, result.added), (0, 0));
    assert!(library.bookmarks().is_empty());
    let big = " ".repeat(LARGEST_FILE + 1);
    assert_eq!(library.import_bookmarks_html(big, "x".into()).found, 0);
    // Pages that cannot be kept are found but not added.
    let result = library.import_bookmarks_html(
        "<DL><DT><A HREF=\"javascript:1\">Script</A><DT><A HREF=\"https://ok.example/\">Ok</A></DL>".into(),
        "Odd".into(),
    );
    assert_eq!((result.found, result.added), (2, 1));
}
