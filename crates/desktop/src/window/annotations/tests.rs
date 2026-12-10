use super::*;

pub(super) fn parse(
    action: &str,
    pairs: &'static [(&'static str, &'static str)],
) -> Option<AnnotationEdit> {
    let field = move |name: &str| {
        pairs
            .iter()
            .find(|(key, _)| *key == name)
            .map_or("", |(_, value)| *value)
    };
    AnnotationEdit::parse(action, &field)
}

#[test]
fn page_forms_become_changes_to_highlights() {
    assert_eq!(
        parse(
            "annotation-edit",
            &[("id", "4"), ("note", "  remember "), ("color", "blue")]
        ),
        Some(AnnotationEdit::Edit {
            id: 4,
            note: "remember".into(),
            color: HighlightColor::Blue
        })
    );
    assert_eq!(
        parse("annotation-edit", &[("id", "4"), ("color", "red")]),
        None
    );
    assert_eq!(
        parse("annotation-edit", &[("id", "x"), ("color", "blue")]),
        None
    );
    assert_eq!(
        parse("annotation-delete", &[("value", "9")]),
        Some(AnnotationEdit::Delete(9))
    );
    assert_eq!(parse("annotation-delete", &[("value", "")]), None);
    assert_eq!(
        parse("annotation-goto", &[("value", "2")]),
        Some(AnnotationEdit::GoTo(2))
    );
    assert_eq!(
        parse("annotation-export", &[("value", "export")]),
        Some(AnnotationEdit::Export)
    );
    assert_eq!(
        parse("annotation-copy", &[("value", "copy")]),
        Some(AnnotationEdit::Copy)
    );
    assert_eq!(parse("annotation-other", &[("value", "1")]), None);
}

#[test]
fn a_page_is_named_by_its_own_address_and_nothing_else() {
    assert_eq!(
        parse(
            "annotation-delete-page",
            &[("value", "https://example.com/a?x=1")]
        ),
        Some(AnnotationEdit::DeletePage(
            "https://example.com/a?x=1".into()
        ))
    );
    // An address with a fragment is not how pages are kept: it names nothing.
    assert_eq!(
        parse(
            "annotation-delete-page",
            &[("value", "https://example.com/a#x")]
        ),
        None
    );
    assert_eq!(
        parse("annotation-delete-page", &[("value", "about:blank")]),
        None
    );
}

#[test]
fn the_script_is_told_where_each_highlight_is_and_how_to_paint_it() {
    let annotation = Annotation {
        id: 3,
        exact: "quick".into(),
        prefix: "The ".into(),
        suffix: " fox".into(),
        note: "a note".into(),
        color: HighlightColor::Pink,
        created_at: 1,
    };
    let found = [
        (
            3,
            AnnotationFound {
                start: 4,
                end: 9,
                exact: true,
            },
        ),
        (
            8,
            AnnotationFound {
                start: 0,
                end: 1,
                exact: true,
            },
        ),
    ];
    let payload = painting(12, &[annotation], &found);
    assert_eq!(payload["version"], json!(12));
    // One that is no longer in the profile is left out.
    assert_eq!(payload["items"].as_array().unwrap().len(), 1);
    assert_eq!(
        payload["items"][0],
        json!({"id": 3, "start": 4, "end": 9, "color": "pink", "note": "a note"})
    );
}

#[test]
fn what_the_script_reads_comes_back_as_text_and_a_version() {
    let reply = json!({"result": {"type": "object", "value": {"text": "a b", "version": 2, "truncated": false}}});
    let read = read(&reply).unwrap();
    assert_eq!((read.text.as_str(), read.version), ("a b", 2));
    assert!(super::read(&json!({"result": {"type": "object", "value": null}})).is_none());
    assert!(super::read(&json!({})).is_none());
}
