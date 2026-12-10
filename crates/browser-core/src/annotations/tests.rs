//! Tests of the annotations.

use super::*;

const NOW: u64 = 1_796_515_200;

fn utf16(text: &str) -> Vec<u16> {
    text.encode_utf16().collect()
}

fn annotation(exact: &str, prefix: &str, suffix: &str) -> Annotation {
    Annotation {
        id: 1,
        exact: exact.into(),
        prefix: prefix.into(),
        suffix: suffix.into(),
        note: String::new(),
        color: HighlightColor::Yellow,
        created_at: NOW,
    }
}

#[test]
fn a_page_is_kept_under_its_address_without_the_fragment() {
    assert_eq!(
        page_key("https://example.com/a?x=1#part").as_deref(),
        Some("https://example.com/a?x=1")
    );
    assert_eq!(
        page_key("https://example.com").as_deref(),
        Some("https://example.com/")
    );
    assert_eq!(page_key("about:blank"), None);
    assert_eq!(page_key("sid://settings"), None);
    assert_eq!(page_key("file:///etc/passwd"), None);
    assert_eq!(page_key("not an address"), None);
}

#[test]
fn a_highlight_is_kept_with_its_quote_and_not_twice() {
    let mut all = Annotations::default();
    let id = all
        .add(
            "https://example.com/a#x",
            " A page ",
            ("  some   words\nhere ", "before it", "after it"),
            HighlightColor::Green,
            " a note ",
            NOW,
        )
        .unwrap();
    let item = &all.for_page("https://example.com/a")[0];
    assert_eq!(item.exact, "some words here");
    assert_eq!(
        (item.note.as_str(), item.color),
        ("a note", HighlightColor::Green)
    );
    assert_eq!(all.pages[0].title, "A page");
    // The same words in the same place are the same highlight.
    let again = all.add(
        "https://example.com/a",
        "A page",
        ("some words here", "before it", "after it"),
        HighlightColor::Pink,
        "",
        NOW,
    );
    assert_eq!(again, Some(id));
    assert_eq!(all.count(), 1);
    // The same words somewhere else on the page are another.
    let other = all
        .add(
            "https://example.com/a",
            "A page",
            ("some words here", "else", "where"),
            HighlightColor::Yellow,
            "",
            NOW,
        )
        .unwrap();
    assert_ne!(other, id);
    assert_eq!(all.count(), 2);
    // Not a web page, and nothing to highlight.
    assert_eq!(
        all.add(
            "about:blank",
            "",
            ("x", "", ""),
            HighlightColor::Yellow,
            "",
            NOW
        ),
        None
    );
    assert_eq!(
        all.add(
            "https://example.com/a",
            "",
            ("   ", "", ""),
            HighlightColor::Yellow,
            "",
            NOW
        ),
        None
    );
}

#[test]
fn the_context_kept_is_a_few_words_either_side() {
    let mut all = Annotations::default();
    let before = "x".repeat(100);
    let after = "y".repeat(100);
    all.add(
        "https://example.com/",
        "",
        ("quote", &before, &after),
        HighlightColor::Yellow,
        "",
        NOW,
    );
    let item = &all.for_page("https://example.com/")[0];
    assert_eq!(item.prefix.chars().count(), CONTEXT);
    assert_eq!(item.suffix.chars().count(), CONTEXT);
    let long = "z".repeat(LONGEST_EXACT + 10);
    all.add(
        "https://example.com/",
        "",
        (&long, "", ""),
        HighlightColor::Yellow,
        "",
        NOW,
    );
    assert_eq!(
        all.for_page("https://example.com/")[1]
            .exact
            .chars()
            .count(),
        LONGEST_EXACT
    );
}

#[test]
fn there_are_never_too_many() {
    let mut all = Annotations::default();
    for number in 0..MAX_PER_PAGE {
        assert!(
            all.add(
                "https://example.com/",
                "",
                (&format!("quote {number}"), "", ""),
                HighlightColor::Yellow,
                "",
                NOW
            )
            .is_some()
        );
    }
    assert_eq!(
        all.add(
            "https://example.com/",
            "",
            ("one more", "", ""),
            HighlightColor::Yellow,
            "",
            NOW
        ),
        None
    );
    for number in 1..MAX_PAGES {
        assert!(
            all.add(
                &format!("https://example.com/{number}"),
                "",
                ("q", "", ""),
                HighlightColor::Yellow,
                "",
                NOW
            )
            .is_some()
        );
    }
    assert_eq!(
        all.add(
            "https://other.example/",
            "",
            ("q", "", ""),
            HighlightColor::Yellow,
            "",
            NOW
        ),
        None
    );
}

#[test]
fn notes_and_colours_change_and_a_page_goes_with_its_last_highlight() {
    let mut all = Annotations::default();
    let first = all
        .add(
            "https://example.com/a",
            "A",
            ("one", "", ""),
            HighlightColor::Yellow,
            "",
            NOW,
        )
        .unwrap();
    let second = all
        .add(
            "https://example.com/a",
            "A",
            ("two", "", ""),
            HighlightColor::Yellow,
            "",
            NOW,
        )
        .unwrap();
    let third = all
        .add(
            "https://example.com/b",
            "B",
            ("three", "", ""),
            HighlightColor::Yellow,
            "",
            NOW,
        )
        .unwrap();
    assert!(all.set_note(first, "  remember  "));
    assert!(all.set_color(first, HighlightColor::Blue));
    assert!(!all.set_note(99, "x"));
    let (page, item) = all.find(first).unwrap();
    assert_eq!(
        (page.url.as_str(), item.note.as_str(), item.color),
        ("https://example.com/a", "remember", HighlightColor::Blue)
    );
    assert!(all.remove(first));
    assert!(all.has_page("https://example.com/a"));
    assert!(all.remove(second));
    assert!(
        !all.has_page("https://example.com/a"),
        "the page goes with its last"
    );
    assert!(!all.remove(second));
    assert!(all.remove_page("https://example.com/b#frag"));
    assert!(all.is_empty());
    // Ids are never used twice, not even after a removal.
    let again = all
        .add(
            "https://example.com/c",
            "",
            ("four", "", ""),
            HighlightColor::Yellow,
            "",
            NOW,
        )
        .unwrap();
    assert!(again > third);
}

#[test]
fn a_quote_is_found_where_it_is_with_utf16_offsets() {
    let text = utf16("Héllo wörld 😀 and the quick brown fox jumps");
    let found = locate(&text, &annotation("quick brown fox", "and the", "jumps")).unwrap();
    assert!(found.exact);
    let slice = String::from_utf16(&text[found.start..found.end]).unwrap();
    assert_eq!(slice, "quick brown fox");
    // The emoji counts as two units, as it does for the page.
    assert_eq!(
        found.start,
        "Héllo wörld 😀 and the ".encode_utf16().count()
    );
    assert!(locate(&text, &annotation("", "", "")).is_none());
    assert!(locate(&text, &annotation("not on this page at all", "", "")).is_none());
}

#[test]
fn the_same_words_are_told_apart_by_what_is_around_them() {
    let text = utf16("the red car stopped. then the red car left. last the red car came back");
    let at = |prefix: &str, suffix: &str| {
        let found = locate(&text, &annotation("red car", prefix, suffix)).unwrap();
        found.start
    };
    assert_eq!(
        at("then the ", " left"),
        "the red car stopped. then the ".encode_utf16().count()
    );
    assert_eq!(
        at("last the ", " came"),
        "the red car stopped. then the red car left. last the "
            .encode_utf16()
            .count()
    );
    assert_eq!(
        at("", ""),
        "the ".encode_utf16().count(),
        "with no context, the first"
    );
    assert_eq!(at("zzz", "qqq"), "the ".encode_utf16().count());
}

#[test]
fn text_that_changed_a_little_is_still_found_and_text_that_changed_a_lot_is_not() {
    let text =
        utf16("Intro. The quick brown foxes jump over the lazy dogs near the river. Outro.");
    let note = annotation(
        "The quick brown fox jumps over the lazy dog",
        "Intro. ",
        " near the river",
    );
    let found = locate(&text, &note).unwrap();
    assert!(!found.exact);
    let slice = String::from_utf16(&text[found.start..found.end]).unwrap();
    assert!(slice.starts_with("The quick brown fox"), "{slice}");
    assert!(slice.contains("lazy dog"), "{slice}");
    let rewritten =
        utf16("Intro. A fast auburn canine leaps above a sleepy hound near the river. Outro.");
    assert!(locate(&rewritten, &note).is_none());
    // Short quotes are only ever found as they were written.
    let short = annotation("quick fox", "", "");
    assert!(locate(&utf16("the quick brown fox"), &short).is_none());
}

#[test]
fn every_annotation_of_a_page_is_located_in_its_text() {
    let annotations = vec![
        Annotation {
            id: 7,
            ..annotation("second", "first ", " third")
        },
        Annotation {
            id: 8,
            ..annotation("missing words", "", "")
        },
        Annotation {
            id: 9,
            ..annotation("first", "", " second")
        },
    ];
    let found = locate_all("first second third", &annotations);
    assert_eq!(found.iter().map(|(id, _)| *id).collect::<Vec<_>>(), [7, 9]);
    assert_eq!((found[0].1.start, found[0].1.end), (6, 12));
}

#[test]
fn highlights_export_as_quotes_under_the_page_that_has_them() {
    let mut all = Annotations::default();
    all.add(
        "https://example.com/a(1)",
        "A [page]",
        ("worth *keeping*", "", ""),
        HighlightColor::Yellow,
        "mine",
        NOW,
    );
    all.add(
        "https://example.com/b",
        "",
        ("another", "", ""),
        HighlightColor::Pink,
        "",
        NOW,
    );
    let text = markdown(&all.pages);
    assert!(text.starts_with("# Highlights\n"));
    assert!(text.contains("## [A \\[page\\]](https://example.com/a%281%29)"));
    assert!(text.contains("> worth \\*keeping\\*\n\nmine\n"));
    assert!(text.contains("## [https://example.com/b](https://example.com/b)"));
    assert!(text.contains("> another\n"));
}

#[test]
fn colours_have_words_and_a_profile_without_annotations_loads() {
    for (color, word, _) in HighlightColor::OPTIONS {
        assert_eq!(color.key(), word);
        assert_eq!(HighlightColor::from_key(word), Some(color));
    }
    assert_eq!(HighlightColor::from_key("red"), None);
    let older: Annotations = serde_json::from_str("{}").unwrap();
    assert!(older.is_empty());
    let mut all = Annotations::default();
    all.add(
        "https://example.com/",
        "T",
        ("q", "p", "s"),
        HighlightColor::Blue,
        "n",
        NOW,
    );
    let text = serde_json::to_string(&all).unwrap();
    let back: Annotations = serde_json::from_str(&text).unwrap();
    assert_eq!(back, all);
}
