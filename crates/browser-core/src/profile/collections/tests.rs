//! Tests of the collections.

use super::*;

const NOW: u64 = 1_796_515_200; // 2026-12-06

fn with_collections() -> Vec<Bookmark> {
    let mut bookmarks = vec![Bookmark::Page(Link::new("Top", "https://top.example/"))];
    let reading = create(&mut bookmarks, "Collections", "Reading").unwrap();
    let research = create(&mut bookmarks, "Collections", "Research").unwrap();
    assert_eq!((reading, research), (0, 1));
    bookmarks
}

#[test]
fn the_top_folder_is_found_by_its_english_or_korean_title() {
    let mut bookmarks = vec![Bookmark::Folder {
        title: "Collections".into(),
        pages: Vec::new(),
        folders: vec![Bookmark::Folder {
            title: "One".into(),
            pages: Vec::new(),
            folders: Vec::new(),
        }],
    }];
    assert_eq!(root(&bookmarks), Some(0));
    assert_eq!(list(&bookmarks)[0].title, "One");
    if let Bookmark::Folder { title, .. } = &mut bookmarks[0] {
        *title = " 컬렉션 ".into();
    }
    assert_eq!(root(&bookmarks), Some(0));
    // A folder renamed to anything else is an ordinary bookmark folder again.
    if let Bookmark::Folder { title, .. } = &mut bookmarks[0] {
        *title = "Mine".into();
    }
    assert_eq!(root(&bookmarks), None);
    assert!(list(&bookmarks).is_empty());
}

#[test]
fn a_collection_is_made_in_the_top_folder_which_is_made_first_and_then_kept() {
    let mut bookmarks = vec![Bookmark::Page(Link::new("Top", "https://top.example/"))];
    assert_eq!(create(&mut bookmarks, "컬렉션", "  Trip   plans "), Some(0));
    assert_eq!(root(&bookmarks), Some(1));
    assert!(matches!(&bookmarks[1], Bookmark::Folder { title, .. } if title == "컬렉션"));
    // The next one goes to the folder that is there, whatever the language now.
    assert_eq!(create(&mut bookmarks, "Collections", "Recipes"), Some(1));
    assert_eq!(bookmarks.len(), 2);
    assert_eq!(list(&bookmarks)[0].title, "Trip plans");
    // Not an empty name, not one that is taken (whatever its case), not a name too long to keep.
    assert_eq!(create(&mut bookmarks, "Collections", "   "), None);
    assert_eq!(create(&mut bookmarks, "Collections", "recipes"), None);
    let long = "x".repeat(500);
    let made = create(&mut bookmarks, "Collections", &long).unwrap();
    assert_eq!(list(&bookmarks)[made].title.chars().count(), LONGEST_NAME);
}

#[test]
fn there_are_never_too_many_collections_or_items() {
    let mut bookmarks = Vec::new();
    for number in 0..MAX_COLLECTIONS {
        assert!(create(&mut bookmarks, "Collections", &format!("C{number}")).is_some());
    }
    assert_eq!(create(&mut bookmarks, "Collections", "One more"), None);
    for number in 0..MAX_ITEMS {
        let item = page_item("P", &format!("https://example.com/{number}"), "", NOW).unwrap();
        assert!(add(&mut bookmarks, 0, item).is_some());
    }
    let extra = page_item("P", "https://example.com/extra", "", NOW).unwrap();
    assert_eq!(add(&mut bookmarks, 0, extra), None);
    assert_eq!(list(&bookmarks)[0].items.len(), MAX_ITEMS);
}

#[test]
fn names_are_unique_and_renaming_to_a_taken_name_is_refused() {
    let mut bookmarks = with_collections();
    assert_eq!(unique_name(&bookmarks, "Fresh"), "Fresh");
    assert_eq!(unique_name(&bookmarks, "Reading"), "Reading 2");
    assert!(rename(&mut bookmarks, 1, "Papers"));
    assert!(!rename(&mut bookmarks, 1, "reading"));
    assert!(rename(&mut bookmarks, 1, "PAPERS"));
    assert!(!rename(&mut bookmarks, 9, "Nope"));
    assert_eq!(unique_name(&bookmarks, "Papers"), "Papers 2");
}

#[test]
fn items_are_built_from_what_was_clipped_and_refuse_what_is_not_the_web() {
    let page = page_item(" A page ", "https://example.com/a", " why ", NOW).unwrap();
    assert_eq!(page.title, "A page");
    assert_eq!(page.note(), "why");
    assert_eq!(page.clip_kind(), ClipKind::Page);
    let untitled = page_item("", "https://example.com/b", "", NOW).unwrap();
    assert_eq!(untitled.title, "https://example.com/b");
    assert!(page_item("x", "javascript:alert(1)", "", NOW).is_none());
    assert!(page_item("x", "about:blank", "", NOW).is_none());
    assert!(page_item("x", "sid://settings", "", NOW).is_none());
    assert!(page_item("x", "https://user:pw@example.com/", "", NOW).is_none());

    let text = text_item(
        "Source",
        "https://example.com/s",
        "  Some words\nmore  ",
        NOW,
    )
    .unwrap();
    assert_eq!(text.clip.as_ref().unwrap().text, "Some words\nmore");
    assert_eq!(text.clip_kind(), ClipKind::Text);
    assert!(text_item("Source", "https://example.com/s", "   ", NOW).is_none());
    let long = "é".repeat(LONGEST_TEXT + 50);
    let cut = text_item("S", "https://example.com/s", &long, NOW).unwrap();
    assert_eq!(cut.clip.unwrap().text.chars().count(), LONGEST_TEXT);

    let image = image_item(
        "Source",
        "https://example.com/s",
        "https://img.example/a.png",
        NOW,
    )
    .unwrap();
    assert_eq!(
        image.clip.as_ref().unwrap().image,
        "https://img.example/a.png"
    );
    assert!(
        image_item(
            "S",
            "https://example.com/s",
            "data:image/png;base64,AAAA",
            NOW
        )
        .is_none()
    );
    assert!(image_item("S", "https://example.com/s", "file:///etc/passwd", NOW).is_none());
}

#[test]
fn the_same_thing_is_not_added_twice_but_two_texts_of_one_page_are() {
    let mut bookmarks = with_collections();
    let page = page_item("P", "https://example.com/p", "", NOW).unwrap();
    assert_eq!(add(&mut bookmarks, 0, page.clone()), Some(0));
    assert_eq!(add(&mut bookmarks, 0, page), Some(0));
    let first = text_item("P", "https://example.com/p", "one", NOW).unwrap();
    let second = text_item("P", "https://example.com/p", "two", NOW).unwrap();
    assert_eq!(add(&mut bookmarks, 0, first.clone()), Some(1));
    assert_eq!(add(&mut bookmarks, 0, second), Some(2));
    assert_eq!(add(&mut bookmarks, 0, first), Some(1));
    assert_eq!(list(&bookmarks)[0].items.len(), 3);
    assert_eq!(
        add(
            &mut bookmarks,
            7,
            text_item("P", "https://x.example/", "t", NOW).unwrap()
        ),
        None
    );
}

#[test]
fn an_item_is_edited_removed_and_moved_only_while_it_is_the_one_that_was_shown() {
    let mut bookmarks = with_collections();
    for number in 0..3 {
        let item = page_item(
            &format!("P{number}"),
            &format!("https://example.com/{number}"),
            "",
            NOW,
        )
        .unwrap();
        add(&mut bookmarks, 0, item);
    }
    // A stale address changes nothing.
    assert!(!edit_item(
        &mut bookmarks,
        0,
        1,
        "https://example.com/9",
        "T",
        "n"
    ));
    assert!(!remove_item(&mut bookmarks, 0, 1, "https://example.com/9"));
    assert!(edit_item(
        &mut bookmarks,
        0,
        1,
        "https://example.com/1",
        " Better ",
        " a note "
    ));
    let item = &list(&bookmarks)[0].items[1];
    assert_eq!((item.title.as_str(), item.note()), ("Better", "a note"));
    // An empty title keeps the old one.
    assert!(edit_item(
        &mut bookmarks,
        0,
        1,
        "https://example.com/1",
        "",
        ""
    ));
    assert_eq!(list(&bookmarks)[0].items[1].title, "Better");
    assert!(move_item(&mut bookmarks, 0, 0, 2));
    let urls: Vec<_> = list(&bookmarks)[0]
        .items
        .iter()
        .map(|item| item.url.clone())
        .collect();
    assert_eq!(
        urls,
        [
            "https://example.com/1",
            "https://example.com/2",
            "https://example.com/0"
        ]
    );
    assert!(!move_item(&mut bookmarks, 0, 0, 3));
    assert!(transfer_item(
        &mut bookmarks,
        0,
        0,
        "https://example.com/1",
        1
    ));
    assert_eq!(list(&bookmarks)[0].items.len(), 2);
    assert_eq!(list(&bookmarks)[1].items[0].url, "https://example.com/1");
    assert!(!transfer_item(
        &mut bookmarks,
        0,
        0,
        "https://example.com/2",
        0
    ));
    assert!(!transfer_item(
        &mut bookmarks,
        0,
        5,
        "https://example.com/2",
        1
    ));
    assert!(remove_item(&mut bookmarks, 0, 0, "https://example.com/2"));
    assert_eq!(list(&bookmarks)[0].items.len(), 1);
}

#[test]
fn collections_are_reordered_and_deleted_and_the_top_folder_stays() {
    let mut bookmarks = with_collections();
    create(&mut bookmarks, "Collections", "Third");
    assert!(move_collection(&mut bookmarks, 2, 0));
    let titles: Vec<_> = list(&bookmarks)
        .iter()
        .map(|c| c.title.to_owned())
        .collect();
    assert_eq!(titles, ["Third", "Reading", "Research"]);
    assert!(!move_collection(&mut bookmarks, 0, 3));
    assert!(delete(&mut bookmarks, 1));
    assert!(delete(&mut bookmarks, 1));
    assert!(delete(&mut bookmarks, 0));
    assert!(!delete(&mut bookmarks, 0));
    assert_eq!(root(&bookmarks), Some(1));
    assert!(list(&bookmarks).is_empty());
}

#[test]
fn a_plain_bookmark_is_a_page_and_a_clip_survives_a_save_and_an_older_file() {
    let plain = Link::new("Plain", "https://example.com/");
    assert_eq!(plain.clip_kind(), ClipKind::Page);
    assert_eq!(plain.note(), "");
    let text = serde_json::to_string(&plain).unwrap();
    assert!(
        !text.contains("clip"),
        "a bookmark keeps the shape it had: {text}"
    );
    let older: Link =
        serde_json::from_str(r#"{"title":"Old","url":"https://old.example/"}"#).unwrap();
    assert!(older.clip.is_none());
    let clipped = text_item("S", "https://example.com/s", "words", NOW).unwrap();
    let saved = serde_json::to_string(&clipped).unwrap();
    assert!(saved.contains("\"kind\":\"text\""));
    assert!(
        !saved.contains("\"image\""),
        "empty parts are left out: {saved}"
    );
    let back: Link = serde_json::from_str(&saved).unwrap();
    assert_eq!(back, clipped);
}

#[test]
fn collections_travel_with_a_profile_and_a_clip_that_is_not_the_web_does_not() {
    let mut source = crate::Profile::default();
    create(&mut source.bookmarks, "Collections", "Reading");
    for item in [
        text_item("P", "https://example.com/p", "one", NOW).unwrap(),
        text_item("P", "https://example.com/p", "two", NOW).unwrap(),
        image_item(
            "P",
            "https://example.com/p",
            "https://img.example/a.png",
            NOW,
        )
        .unwrap(),
        page_item("P", "https://example.com/p", "a note", NOW).unwrap(),
    ] {
        add(&mut source.bookmarks, 0, item);
    }
    // A file that was edited by hand, or came from somewhere else, can name anything.
    if let Some(Bookmark::Folder { folders, .. }) = source.bookmarks.get_mut(0)
        && let Some(Bookmark::Folder { pages, .. }) = folders.get_mut(0)
    {
        pages.push(Link {
            clip: Some(Clip {
                kind: ClipKind::Image,
                image: "javascript:alert(1)".into(),
                ..Clip::default()
            }),
            ..Link::new("Evil", "https://example.com/evil")
        });
    }
    let transfer = crate::ProfileTransfer::capture(&source);
    let mut target = crate::Profile::default();
    transfer.apply(&mut target);
    let items = &list(&target.bookmarks)[0].items;
    assert_eq!(
        items.len(),
        4,
        "two texts of one page, a picture and a page with a note"
    );
    assert_eq!(items[0].clip.as_ref().unwrap().text, "one");
    assert_eq!(items[1].clip.as_ref().unwrap().text, "two");
    assert_eq!(items[3].note(), "a note");
    assert!(items.iter().all(|item| item.title != "Evil"));
    // Applying it again adds nothing.
    transfer.apply(&mut target);
    assert_eq!(list(&target.bookmarks)[0].items.len(), 4);
}

#[test]
fn dates_are_written_as_the_calendar_days_they_are() {
    assert_eq!(date_text(0), "1970-01-01");
    assert_eq!(date_text(951_782_400), "2000-02-29");
    assert_eq!(date_text(NOW), "2026-12-06");
    assert_eq!(date_text(NOW + 86_399), "2026-12-06");
    assert_eq!(date_text(NOW + 86_400), "2026-12-07");
}

fn sample_items() -> Vec<Link> {
    vec![
        page_item(
            "A [page] (1)",
            "https://example.com/a(1)",
            "Read *later*",
            NOW,
        )
        .unwrap(),
        text_item(
            "Source <b>",
            "https://example.com/s",
            "Line one\n\nLine [two]",
            NOW,
        )
        .unwrap(),
        image_item(
            "Pic",
            "https://example.com/p",
            "https://img.example/a.png",
            NOW,
        )
        .unwrap(),
    ]
}

#[test]
fn markdown_quotes_text_escapes_brackets_and_keeps_addresses_whole() {
    let out = markdown("Trip *plans*", &sample_items());
    assert!(out.starts_with("# Trip \\*plans\\*\n\n"));
    assert!(out.contains("- [A \\[page\\] (1)](https://example.com/a%281%29)"));
    assert!(out.contains("  Read \\*later\\*"));
    assert!(out.contains(
        "> Line one\n>\n> Line \\[two\\]\n>\n> — [Source \\<b\\>](https://example.com/s)"
    ));
    assert!(out.contains("![Pic](https://img.example/a.png)"));
    // Nothing here can become a link or markup of its own.
    assert!(!out.contains("<b>"));
}

#[test]
fn html_escapes_everything_and_only_links_web_addresses() {
    let mut items = sample_items();
    items.push(
        text_item(
            "<script>x</script>",
            "https://example.com/s",
            "a & b \"c\"",
            NOW,
        )
        .unwrap(),
    );
    let out = html("Plans <1>", &items);
    assert!(out.contains("<title>Plans &lt;1&gt;</title>"));
    assert!(out.contains("&lt;script&gt;x&lt;/script&gt;"));
    assert!(!out.contains("<script>"));
    assert!(out.contains("<blockquote>a &amp; b &quot;c&quot;</blockquote>"));
    assert!(out.contains("<img src=\"https://img.example/a.png\""));
    assert!(out.contains("<small>2026-12-06</small>"));
    assert_eq!(out.matches("<article>").count(), 4);
}

#[test]
fn csv_quotes_fields_and_keeps_a_spreadsheet_from_running_a_cell() {
    let mut items = sample_items();
    items.push(
        text_item(
            "=HYPERLINK(\"http://evil.example\")",
            "https://example.com/s",
            "@SUM(1)\n\"q\"",
            NOW,
        )
        .unwrap(),
    );
    let out = csv("Plans", &items);
    let mut lines = out.split("\r\n");
    assert_eq!(
        lines.next(),
        Some("Collection,Type,Title,Address,Text,Image,Note,Added")
    );
    let first = lines.next().unwrap();
    assert!(first.starts_with("\"Plans\",\"page\",\"A [page] (1)\","));
    assert!(first.ends_with(",\"2026-12-06\""));
    assert!(out.contains("\"'=HYPERLINK(\"\"http://evil.example\"\")\""));
    assert!(out.contains("\"'@SUM(1)\n\"\"q\"\"\""));
    // The name of a collection is guarded like the rest.
    assert!(csv("=1+1", &items[..1]).contains("\"'=1+1\""));
}

#[test]
fn all_the_collections_export_together() {
    let mut bookmarks = with_collections();
    add(
        &mut bookmarks,
        0,
        page_item("P", "https://example.com/p", "", NOW).unwrap(),
    );
    add(
        &mut bookmarks,
        1,
        text_item("Q", "https://example.com/q", "quoted", NOW).unwrap(),
    );
    let md = markdown_all(&bookmarks);
    assert!(md.starts_with("# Collections\n"));
    assert!(md.contains("## Reading") && md.contains("## Research"));
    let html = html_all(&bookmarks);
    assert!(html.contains("<h2>Reading</h2>") && html.contains("<h2>Research</h2>"));
    let csv = csv_all(&bookmarks);
    assert_eq!(csv.matches("\r\n").count(), 3);
    assert!(csv.contains("\"Research\",\"text\""));
}
