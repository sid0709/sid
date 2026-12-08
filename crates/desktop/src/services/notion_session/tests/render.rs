use serde_json::{Value, json};

use super::super::{
    args::{compact, page_url},
    call,
};
use super::{
    run,
    sim::{Sim, block, uid},
};

fn rich(text: &str) -> Value {
    json!([[text]])
}

fn with(mut value: Value, key: &str, extra: Value) -> Value {
    value[key] = extra;
    value
}

fn properties(mut value: Value, key: &str, rich: Value) -> Value {
    value["properties"][key] = rich;
    value
}

const REPORT: &str = "# Heading\n\n\
    A paragraph with **bold**, a [link](https://a.example/x) and `code`.\n\n\
    - first\n  - nested\n- second\n\n\
    1. one\n2. two\n\n\
    - [ ] open\n- [x] done\n\n\
    > quoted\n\n\
    ```rust\nfn main() {}\n```\n\n\
    ---\n\n\
    | Item | Price |\n| --- | --- |\n| A | $1 |\n| B \\| pipe | [src](https://b.example) |\n\n\
    [Child](CHILD)\n\n\
    [Example](https://example.com)";

/// A report page that has every kind of block the renderer knows.
fn report() -> (Sim, String) {
    let sim = Sim::default();
    let ids: Vec<String> = (1..=19).map(uid).collect();
    let [
        page,
        h,
        p,
        b1,
        b1a,
        b2,
        n1,
        n2,
        t1,
        t2,
        q,
        code,
        div,
        table,
        r1,
        r2,
        r3,
        child,
        bm,
    ] = <[String; 19]>::try_from(ids).unwrap();
    let kids = |ids: &[&String]| ids.iter().map(|id| (*id).clone()).collect::<Vec<_>>();
    let body = [
        &h, &p, &b1, &b2, &n1, &n2, &t1, &t2, &q, &code, &div, &table, &child, &bm,
    ];
    sim.add(
        &page,
        block(&page, "page", &uid(99), rich("Report"), &kids(&body)),
    );
    sim.add(&h, block(&h, "header", &page, rich("Heading"), &[]));
    let mixed = json!([
        ["A paragraph with "],
        ["bold", [["b"]]],
        [", a "],
        ["link", [["a", "https://a.example/x"]]],
        [" and "],
        ["code", [["c"]]],
        ["."]
    ]);
    sim.add(&p, block(&p, "text", &page, mixed, &[]));
    sim.add(
        &b1,
        block(&b1, "bulleted_list", &page, rich("first"), &kids(&[&b1a])),
    );
    sim.add(&b1a, block(&b1a, "bulleted_list", &b1, rich("nested"), &[]));
    sim.add(&b2, block(&b2, "bulleted_list", &page, rich("second"), &[]));
    sim.add(&n1, block(&n1, "numbered_list", &page, rich("one"), &[]));
    sim.add(&n2, block(&n2, "numbered_list", &page, rich("two"), &[]));
    let todo = |id: &String, text: &str, mark: &str| {
        properties(
            block(id, "to_do", &page, rich(text), &[]),
            "checked",
            json!([[mark]]),
        )
    };
    sim.add(&t1, todo(&t1, "open", "No"));
    sim.add(&t2, todo(&t2, "done", "Yes"));
    sim.add(&q, block(&q, "quote", &page, rich("quoted"), &[]));
    let source = properties(
        block(&code, "code", &page, rich("fn main() {}"), &[]),
        "language",
        rich("Rust"),
    );
    sim.add(&code, source);
    sim.add(&div, block(&div, "divider", &page, json!([]), &[]));
    let format =
        json!({ "table_block_column_order": ["ca", "cb"], "table_block_column_header": true });
    sim.add(
        &table,
        with(
            block(&table, "table", &page, json!([]), &kids(&[&r1, &r2, &r3])),
            "format",
            format,
        ),
    );
    let row = |id: &String, first: Value, second: Value| {
        let value = block(id, "table_row", &table, json!([]), &[]);
        with(value, "properties", json!({ "ca": first, "cb": second }))
    };
    sim.add(&r1, row(&r1, rich("Item"), rich("Price")));
    sim.add(&r2, row(&r2, rich("A"), rich("$1")));
    sim.add(
        &r3,
        row(
            &r3,
            rich("B | pipe"),
            json!([["src", [["a", "https://b.example"]]]]),
        ),
    );
    let under = block(&child, "page", &page, rich("Child"), &[uid(98)]);
    sim.add(&child, under);
    let link = properties(
        block(&bm, "bookmark", &page, rich("Example"), &[]),
        "link",
        rich("https://example.com"),
    );
    sim.add(&bm, link);
    (sim, page)
}

fn read(sim: &Sim, page: &str) -> Value {
    run(
        sim,
        "notion_page",
        json!({ "page_id": page, "view": "markdown" }),
    )
    .unwrap()
}

#[test]
fn a_page_reads_as_markdown_with_every_kind_of_block() {
    let (sim, page) = report();
    let out = read(&sim, &page);
    let child = page_url(&uid(18));
    assert_eq!(out["markdown"], REPORT.replace("CHILD", &child));
    assert_eq!(out["title"], "Report");
    assert_eq!(out["blocks"], 18);
    assert_eq!(out["truncated"], false);
    assert_eq!(
        out["url"],
        format!("https://www.notion.so/{}", compact(&page))
    );
    assert_eq!(
        sim.requests("loadPageChunk"),
        [
            json!({ "pageId": page, "limit": 100, "chunkNumber": 0, "cursor": { "stack": [] }, "verticalColumns": false })
        ]
    );
    // The first chunk carried every block, so nothing more was asked for. The child page's own
    // children are not part of this page and were never asked for.
    assert!(sim.requests("syncRecordValuesMain").is_empty());
}

#[test]
fn both_record_envelopes_read_the_same() {
    let (sim, page) = report();
    let newer = read(&sim, &page);
    sim.old_envelope.set(true);
    assert_eq!(read(&sim, &page), newer);
}

#[test]
fn children_a_chunk_did_not_carry_are_fetched_once_each() {
    let (sim, page) = report();
    let whole = read(&sim, &page);
    sim.chunk_cap.set(3);
    sim.log.borrow_mut().clear();
    assert_eq!(read(&sim, &page), whole);
    let asked: Vec<Value> = sim.requests("syncRecordValuesMain");
    assert!((1..=8).contains(&asked.len()), "{} rounds", asked.len());
    let mut ids: Vec<String> = asked
        .iter()
        .flat_map(|body| body["requests"].as_array().unwrap().iter())
        .map(|request| {
            assert_eq!(request["table"], "block");
            assert_eq!(request["version"], -1);
            request["id"].as_str().unwrap().to_owned()
        })
        .collect();
    let all = ids.len();
    ids.sort();
    ids.dedup();
    assert_eq!(ids.len(), all, "a block was asked for twice");
}

#[test]
fn a_loop_in_the_data_ends_and_a_missing_child_is_asked_for_once() {
    let sim = Sim::default();
    let (page, a, b, ghost) = (uid(1), uid(2), uid(3), uid(4));
    sim.add(
        &page,
        block(
            &page,
            "page",
            &uid(99),
            rich("Loop"),
            &[a.clone(), ghost.clone()],
        ),
    );
    sim.add(
        &a,
        block(&a, "text", &page, rich("A text"), std::slice::from_ref(&b)),
    );
    sim.add(
        &b,
        block(&b, "text", &a, rich("B text"), std::slice::from_ref(&a)),
    );
    let out = read(&sim, &page);
    assert_eq!(out["markdown"], "A text\n\nB text");
    assert_eq!(out["blocks"], 2);
    let asked = sim.requests("syncRecordValuesMain");
    assert_eq!(asked.len(), 1);
    assert_eq!(asked[0]["requests"][0]["id"], ghost);
}

#[test]
fn blocks_in_the_trash_are_left_out_and_a_database_says_what_it_is() {
    let sim = Sim::default();
    let (page, live, dead, database) = (uid(1), uid(2), uid(3), uid(4));
    sim.add(
        &page,
        block(
            &page,
            "page",
            &uid(99),
            rich("Notes"),
            &[live.clone(), dead.clone()],
        ),
    );
    sim.add(&live, block(&live, "text", &page, rich("kept"), &[]));
    sim.add(
        &dead,
        with(
            block(&dead, "text", &page, rich("gone"), &[]),
            "alive",
            json!(false),
        ),
    );
    sim.add(
        &database,
        block(&database, "collection_view_page", &uid(99), json!([]), &[]),
    );
    assert_eq!(read(&sim, &page)["markdown"], "kept");
    let out = read(&sim, &database);
    assert_eq!(out["markdown"], "");
    assert!(out["note"].as_str().unwrap().contains("notion_query"));
    sim.add(
        &page,
        with(sim.block_of(&page).unwrap(), "alive", json!(false)),
    );
    let error = run(
        &sim,
        "notion_page",
        json!({ "page_id": page, "view": "markdown" }),
    )
    .unwrap_err();
    assert!(error.contains("in the trash"), "{error}");
}

/// A page is read whole however long it is: a run read the first 48000 characters of a page, which the read cut and said so, and what
/// came of the first 8000 of them was taken for the page. The ceiling that is left is far above what a person writes, and says so.
#[test]
fn a_long_page_is_read_whole_and_a_runaway_is_cut_and_says_so() {
    let sim = Sim::default();
    let page = uid(1);
    let ids: Vec<String> = (10..2510).map(uid).collect();
    sim.add(&page, block(&page, "page", &uid(99), rich("Long"), &ids));
    for id in &ids {
        sim.add(id, block(id, "text", &page, rich(&"x".repeat(100)), &[]));
    }
    // The first chunk carries a hundred blocks, and the rest is fetched round by round.
    sim.chunk_cap.set(100);
    let out = read(&sim, &page);
    assert_eq!(out["truncated"], false);
    let length = out["markdown"].as_str().unwrap().chars().count();
    assert!(length > 250_000, "{length}: more than the 48000 it was cut at, and the 2000 blocks it was read to");
    // The ceiling itself, named small so that the test does not write four million characters.
    let mut records = super::super::records::Records::default();
    for (id, value) in sim.blocks.borrow().iter() {
        records.absorb(&json!({ "block": { id: { "value": { "value": value, "role": "editor" } } } }));
    }
    let mut stats = super::super::richtext::Stats::default();
    let rendered = super::super::render::render_page_within(&records, &page, &mut stats, 40_000);
    assert!(rendered.truncated);
    assert!(rendered.markdown.chars().count() <= 40_000 && rendered.markdown.chars().count() > 30_000);
}

#[test]
fn a_page_that_is_not_visible_and_an_odd_answer_are_explained() {
    let sim = Sim::default();
    let error = run(
        &sim,
        "notion_page",
        json!({ "page_id": uid(5), "view": "markdown" }),
    )
    .unwrap_err();
    assert!(error.contains("visible to this session"), "{error}");
    assert!(
        run(
            &sim,
            "notion_page",
            json!({ "page_id": uid(5), "view": "html" })
        )
        .is_err()
    );
    assert!(
        run(
            &sim,
            "notion_page",
            json!({ "page_id": "../users/me", "view": "markdown" })
        )
        .is_err()
    );

    let odd = super::Canned(Ok(
        json!({ "errorId": "x", "name": "ValidationError", "message": "m" }),
    ));
    let error = call(
        &odd,
        "notion_page",
        &json!({ "page_id": uid(5), "view": "markdown" }),
    )
    .unwrap_err();
    assert_eq!(
        error,
        "loadPageChunk answered without recordMap (keys: errorId, name, message)"
    );
    let transport = super::Canned(Err("Notion returned HTTP 401 (AuthenticationError).".into()));
    let error = call(
        &transport,
        "notion_page",
        &json!({ "page_id": uid(5), "view": "markdown" }),
    )
    .unwrap_err();
    assert_eq!(error, "Notion returned HTTP 401 (AuthenticationError).");
}
