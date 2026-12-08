//! Nothing a model writes, and nothing Notion answers, may panic the parsers or make them crawl.

use std::time::{Duration, Instant};

use serde_json::json;

use super::super::{call, inline::to_rich, parse::parse_markdown};
use super::{Canned, sim::uid};

struct Rng(u64);

impl Rng {
    fn next(&mut self) -> usize {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        usize::try_from(self.0 >> 8).unwrap_or(0)
    }
}

#[test]
fn no_markdown_makes_the_parsers_panic() {
    let tokens = [
        "*",
        "**",
        "***",
        "_",
        "__",
        "~",
        "~~",
        "`",
        "``",
        "```",
        "[",
        "]",
        "(",
        ")",
        "](",
        "\\",
        "<",
        ">",
        "<br>",
        "|",
        "|---|",
        "-",
        "- ",
        "1. ",
        "# ",
        "> ",
        "---",
        " ",
        "  ",
        "\n",
        "\n\n",
        "é",
        "✓",
        "日本",
        "https://a.b/c",
        "http://",
        "mailto:x@y",
        "a",
        "b c",
        "[x](https://y)",
        "![i](u)",
        "\t",
        "\r\n",
        "\\é",
        "`é`",
        "*é*",
        "[é](https://é)",
        "~~é~~",
    ];
    let mut rng = Rng(0x9e37_79b9_7f4a_7c15);
    for _ in 0..4000 {
        let count = rng.next() % 40;
        let text: String = (0..count)
            .map(|_| tokens[rng.next() % tokens.len()])
            .collect();
        let _ = to_rich(&text);
        let _ = parse_markdown(&text);
    }
}

#[test]
fn long_and_deep_markdown_does_not_cost_time_that_grows_with_its_square() {
    let started = Instant::now();
    let nested: String = (0..400)
        .map(|depth| format!("{}- item\n", " ".repeat(depth * 2)))
        .collect();
    let inputs = [
        "[".repeat(12_000),
        "*a ".repeat(4_000),
        "`".repeat(12_000),
        "- ".repeat(6_000),
        format!("{}- x", "\n".repeat(12_000)),
        "> ".repeat(6_000),
        "|".repeat(12_000),
        "<".repeat(12_000),
        "[a](".repeat(3_000),
        "_a ".repeat(4_000),
        format!("{}x{}", "**".repeat(1_250), "**".repeat(1_250)),
        format!("- a\n{}- b", "\n".repeat(10_000)),
        nested,
    ];
    for text in &inputs {
        let _ = to_rich(text);
        let _ = parse_markdown(text);
    }
    // Several seconds is a generous ceiling for a debug build; time that grows with the square of
    // the input would be minutes.
    assert!(
        started.elapsed() < Duration::from_secs(10),
        "took {:?}",
        started.elapsed()
    );
}

#[test]
fn answers_of_the_wrong_shape_are_errors_or_empty_never_panics() {
    let id = uid(1);
    let block = |value: serde_json::Value| json!({ "recordMap": { "block": { id.clone(): { "value": { "value": value } } } } });
    let answers = [
        json!(null),
        json!([]),
        json!("x"),
        json!(1),
        json!(true),
        json!({}),
        json!({ "recordMap": null }),
        json!({ "recordMap": [] }),
        json!({ "recordMap": { "block": [] } }),
        json!({ "recordMap": { "block": { "x": 1 } } }),
        block(json!("text")),
        block(
            json!({ "id": id, "type": 5, "content": "no", "properties": [1, 2], "alive": "yes" }),
        ),
        block(
            json!({ "id": id, "type": "page", "content": [1, null, id], "properties": { "title": "oops" }, "space_id": 7 }),
        ),
        block(
            json!({ "id": id, "type": "table", "format": { "table_block_column_order": "x" }, "content": [id] }),
        ),
        block(
            json!({ "id": id, "type": "collection_view_page", "view_ids": "none", "collection_id": 3 }),
        ),
        json!({ "results": "no" }),
        json!({ "results": [1, null, { "id": 5 }], "recordMap": 3 }),
        json!({ "result": { "reducerResults": [] } }),
        json!({ "u": { "space": [1] }, "space": "x" }),
        json!({ "u": { "space": { "s": 5, "t": { "value": 1 } } } }),
    ];
    let calls = [
        ("notion_page", json!({ "page_id": id, "view": "markdown" })),
        (
            "notion_page",
            json!({ "page_id": id, "view": "properties" }),
        ),
        ("notion_search", json!({})),
        ("notion_query", json!({ "data_source_id": id })),
        (
            "notion_create_page",
            json!({ "parent_page_id": id, "title": "t", "markdown": "m" }),
        ),
        (
            "notion_insert",
            json!({ "page_id": id, "markdown": "m", "position": "end" }),
        ),
        (
            "notion_insert",
            json!({ "page_id": id, "markdown": "m", "position": "start" }),
        ),
        (
            "notion_replace",
            json!({ "page_id": id, "old": "m", "new": "n" }),
        ),
        (
            "notion_replace",
            json!({ "page_id": id, "old": "m", "new": "" }),
        ),
    ];
    for answer in &answers {
        let canned = Canned(Ok(answer.clone()));
        for (tool, args) in &calls {
            let _ = call(&canned, tool, args);
        }
    }
}
