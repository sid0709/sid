use super::*;

pub(super) fn parse(
    action: &str,
    pairs: &'static [(&'static str, &'static str)],
) -> Option<CollectionEdit> {
    let field = move |name: &str| {
        pairs
            .iter()
            .find(|(key, _)| *key == name)
            .map_or("", |(_, value)| *value)
    };
    CollectionEdit::parse(action, &field)
}

#[test]
fn page_forms_become_collection_changes() {
    assert_eq!(
        parse("collection-create", &[("name", "  Trips ")]),
        Some(CollectionEdit::Create("Trips".into()))
    );
    assert_eq!(parse("collection-create", &[("name", "   ")]), None);
    assert_eq!(
        parse("collection-rename", &[("index", "2"), ("name", "Food")]),
        Some(CollectionEdit::Rename {
            index: 2,
            name: "Food".into()
        })
    );
    assert_eq!(
        parse("collection-delete", &[("value", "3")]),
        Some(CollectionEdit::Delete(3))
    );
    assert_eq!(parse("collection-delete", &[("value", "x")]), None);
    assert_eq!(
        parse("collection-move", &[("value", "3/0")]),
        Some(CollectionEdit::MoveCollection { from: 3, to: 0 })
    );
    assert_eq!(parse("collection-move", &[("value", "3")]), None);
    assert_eq!(
        parse("collection-item-move", &[("value", "1/4/2")]),
        Some(CollectionEdit::MoveItem {
            collection: 1,
            from: 4,
            to: 2
        })
    );
    assert_eq!(parse("collection-item-move", &[("value", "1/4/2/9")]), None);
    assert_eq!(parse("collection-item-move", &[("value", "1/4")]), None);
}

#[test]
fn an_item_is_named_by_its_place_and_its_address_and_limits_are_kept() {
    let edit = parse(
        "collection-item-edit",
        &[
            ("collection", "1"),
            ("item", "2"),
            ("url", "https://example.com/a"),
            ("title", " T "),
            ("note", " n "),
            ("to", ""),
        ],
    );
    assert_eq!(
        edit,
        Some(CollectionEdit::EditItem {
            collection: 1,
            item: 2,
            url: "https://example.com/a".into(),
            title: "T".into(),
            note: "n".into(),
            to: None
        })
    );
    assert!(matches!(
        parse(
            "collection-item-edit",
            &[
                ("collection", "1"),
                ("item", "2"),
                ("url", "https://example.com/a"),
                ("to", "0"),
            ],
        ),
        Some(CollectionEdit::EditItem { to: Some(0), .. })
    ));
    // No address: no change, and a place past the limits is no place.
    assert_eq!(
        parse(
            "collection-item-remove",
            &[("collection", "1"), ("item", "2")]
        ),
        None
    );
    assert_eq!(
        parse(
            "collection-item-remove",
            &[
                ("collection", "1"),
                ("item", "500"),
                ("url", "https://example.com/")
            ]
        ),
        None
    );
    assert_eq!(
        parse(
            "collection-item-remove",
            &[
                ("collection", "1"),
                ("item", "499"),
                ("url", "https://example.com/")
            ]
        ),
        Some(CollectionEdit::RemoveItem {
            collection: 1,
            item: 499,
            url: "https://example.com/".into()
        })
    );
    assert!(
        parse(
            "collection-item-edit",
            &[
                ("collection", "1"),
                ("item", "2"),
                ("url", "https://example.com/"),
                ("to", "nope")
            ]
        )
        .is_none()
    );
}

#[test]
fn exports_name_one_collection_or_all_and_a_known_format() {
    assert_eq!(
        parse("collection-export", &[("value", "all:markdown")]),
        Some(CollectionEdit::Export {
            collection: None,
            format: ExportFormat::Markdown
        })
    );
    assert_eq!(
        parse("collection-export", &[("value", "4:csv")]),
        Some(CollectionEdit::Export {
            collection: Some(4),
            format: ExportFormat::Csv
        })
    );
    assert_eq!(parse("collection-export", &[("value", "4:pdf")]), None);
    assert_eq!(parse("collection-export", &[("value", "markdown")]), None);
    assert_eq!(
        parse("collection-copy", &[("value", "all")]),
        Some(CollectionEdit::Copy(None))
    );
    assert_eq!(
        parse("collection-copy", &[("value", "2")]),
        Some(CollectionEdit::Copy(Some(2)))
    );
    assert_eq!(parse("collection-copy", &[("value", "")]), None);
    assert_eq!(parse("collection-unknown", &[("value", "1")]), None);
}

#[test]
fn a_file_is_named_from_the_collection_without_anything_a_system_refuses() {
    assert_eq!(file_stem("Trips"), "Trips");
    assert_eq!(file_stem("a/b\\c:d*e?f\"g<h>i|j"), "a_b_c_d_e_f_g_h_i_j");
    assert_eq!(file_stem("  ..  "), "Sid collection");
    assert_eq!(file_stem(""), "Sid collection");
    assert_eq!(file_stem(&"x".repeat(300)).chars().count(), 80);
    assert_eq!(ExportFormat::Html.extension(), "html");
}
