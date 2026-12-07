use serde_json::{Value, json};

use super::super::{
    inline::to_rich,
    parse::{Kind, Node, block_count, parse_markdown, wanted_links, wanted_tables},
    richtext::{count_links, flat},
};

#[test]
fn inline_marks_and_links_become_rich_text() {
    assert_eq!(
        to_rich(
            "plain **bold** and *it* and `code` and ~~gone~~ [site](https://a.example/x?y=1) end"
        ),
        json!([
            ["plain "],
            ["bold", [["b"]]],
            [" and "],
            ["it", [["i"]]],
            [" and "],
            ["code", [["c"]]],
            [" and "],
            ["gone", [["s"]]],
            [" "],
            ["site", [["a", "https://a.example/x?y=1"]]],
            [" end"]
        ])
    );
    assert_eq!(
        to_rich("**bold [link](https://a.example)**"),
        json!([
            ["bold ", [["b"]]],
            ["link", [["b"], ["a", "https://a.example"]]]
        ])
    );
    assert_eq!(to_rich("***both***"), json!([["both", [["b"], ["i"]]]]));
}

#[test]
fn bare_addresses_are_links_and_keep_their_punctuation_out() {
    assert_eq!(
        to_rich("see https://a.example/path. And (https://b.example/x) or <https://c.example>"),
        json!([
            ["see "],
            ["https://a.example/path", [["a", "https://a.example/path"]]],
            [". And ("],
            ["https://b.example/x", [["a", "https://b.example/x"]]],
            [") or "],
            ["https://c.example", [["a", "https://c.example"]]]
        ])
    );
    assert_eq!(
        to_rich("[w](https://en.wikipedia.org/wiki/Rust_(language))"),
        json!([[
            "w",
            [["a", "https://en.wikipedia.org/wiki/Rust_(language)"]]
        ]])
    );
    assert_eq!(
        count_links(&to_rich("[a](https://x.example) https://y.example")),
        2
    );
}

#[test]
fn markers_that_close_nothing_are_text() {
    for text in [
        "snake_case_name",
        "2 * 3 * 4",
        "a **unclosed",
        "tilde ~ alone",
        "50% of_the_time",
        "[x](foo)",
        "[x]",
    ] {
        assert_eq!(to_rich(text), json!([[text]]), "{text}");
    }
    assert_eq!(to_rich(r"a \* b \| c \\ d"), json!([["a * b | c \\ d"]]));
    assert_eq!(
        to_rich("one<br>two<br />three"),
        json!([["one\ntwo\nthree"]])
    );
    assert_eq!(to_rich(""), json!([]));
    assert_eq!(
        to_rich("é *ü* ✓ `ö`"),
        json!([["é "], ["ü", [["i"]]], [" ✓ "], ["ö", [["c"]]]])
    );
    assert_eq!(to_rich("`` a ` b ``"), json!([["a ` b", [["c"]]]]));
}

/// A block as one line of text: its kind, its words, then its children in brackets.
fn describe(node: &Node) -> String {
    let words = |rich: &Value| flat(rich);
    let own = match &node.kind {
        Kind::Text(rich) => format!("text:{}", words(rich)),
        Kind::Header(level, rich) => format!("h{level}:{}", words(rich)),
        Kind::Bullet(rich) => format!("bullet:{}", words(rich)),
        Kind::Numbered(rich) => format!("number:{}", words(rich)),
        Kind::Todo(rich, checked) => {
            format!("todo{}:{}", if *checked { "x" } else { "" }, words(rich))
        }
        Kind::Quote(rich) => format!("quote:{}", words(rich)),
        Kind::Code { language, text } => format!("code({language}):{text}"),
        Kind::Divider => "divider".to_owned(),
        Kind::Table(rows) => format!("table:{}x{}", rows.len(), rows.first().map_or(0, Vec::len)),
    };
    if node.children.is_empty() {
        own
    } else {
        let inner: Vec<String> = node.children.iter().map(describe).collect();
        format!("{own}[{}]", inner.join(","))
    }
}

fn outline(markdown: &str) -> Vec<String> {
    parse_markdown(markdown)
        .unwrap()
        .iter()
        .map(describe)
        .collect()
}

#[test]
fn blocks_keep_their_kinds_and_lists_nest_by_indent() {
    let markdown = "# Title\n\nIntro line one\nline two\n\n- a\n  - a1\n    - a1x\n  - a2\n- b\n\n\
        1. one\n2) two\n\n- [ ] todo\n- [X] done\n\n> quote\n> more\n\n---\n\n```rust\nfn main() {}\n```\n\n\
        ### Third ###\n#### Fourth\n\n* star\n+ plus\n";
    assert_eq!(
        outline(markdown),
        [
            "h1:Title",
            "text:Intro line one\nline two",
            "bullet:a[bullet:a1[bullet:a1x],bullet:a2]",
            "bullet:b",
            "number:one",
            "number:two",
            "todo:todo",
            "todox:done",
            "quote:quote\nmore",
            "divider",
            "code(Rust):fn main() {}",
            "h3:Third",
            "h3:Fourth",
            "bullet:star",
            "bullet:plus",
        ]
    );
}

#[test]
fn list_items_continue_over_blank_lines_and_indented_lines() {
    assert_eq!(
        outline("- a\n\n- b\n  continued\n\ntext after"),
        ["bullet:a", "bullet:b\ncontinued", "text:text after"]
    );
    assert_eq!(
        outline("- a\ntext right after"),
        ["bullet:a", "text:text right after"]
    );
    assert_eq!(
        outline("1. a\n   - nested\n2. b"),
        ["number:a[bullet:nested]", "number:b"]
    );
}

#[test]
fn code_fences_hold_markdown_as_it_is_and_close_at_the_end_if_open() {
    assert_eq!(
        outline("```\n# not a heading\n- not a list\n```\nafter"),
        [
            "code(Plain Text):# not a heading\n- not a list",
            "text:after"
        ]
    );
    assert_eq!(outline("~~~py\nprint(1)"), ["code(Python):print(1)"]);
    assert_eq!(outline("```weird\nx\n```"), ["code(Plain Text):x"]);
}

#[test]
fn pipe_tables_become_a_table_with_equal_rows() {
    let nodes = parse_markdown(
        "Intro\n| Name | Price |\n|:---|---:|\n| A | $1 |\n| B \\| C | [x](https://a.example) |\n| short |\n\nafter",
    )
    .unwrap();
    assert_eq!(nodes.len(), 3);
    let Kind::Table(rows) = &nodes[1].kind else {
        panic!("a table")
    };
    assert_eq!(rows.len(), 4);
    assert!(rows.iter().all(|row| row.len() == 2));
    assert_eq!(flat(&rows[0][0]), "Name");
    assert_eq!(flat(&rows[2][0]), "B | C");
    assert_eq!(count_links(&rows[2][1]), 1);
    assert_eq!(flat(&rows[3][1]), "");
    assert_eq!(wanted_tables(&nodes), 1);
    assert_eq!(wanted_links(&nodes), 1);
    assert_eq!(block_count(&nodes), 1 + 1 + 4 + 1);
    // No outer pipes, and a separator that is not one.
    assert_eq!(outline("a | b\n--- | ---\n1 | 2"), ["table:2x2"]);
    assert_eq!(
        outline("a | b\nnot | separator"),
        ["text:a | b\nnot | separator"]
    );
}

#[test]
fn a_lot_of_markdown_is_refused_before_anything_is_written() {
    let many = "paragraph\n\n".repeat(501);
    let error = parse_markdown(&many).map(|_| ()).unwrap_err();
    assert!(error.contains("more than 500 blocks"), "{error}");
    assert!(parse_markdown(&"paragraph\n\n".repeat(500)).is_ok());
    let rows = format!("| a |\n|---|\n{}", "| x |\n".repeat(500));
    assert!(parse_markdown(&rows).is_err());
}
