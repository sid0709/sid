use serde_json::{Value, json};

use super::super::{Transport, call};
use super::{
    Canned, run,
    sim::{SPACE, Sim, block, uid, workspace},
};

pub(super) const MARKDOWN: &str = "## Findings\n\n| Model | Price |\n|---|---|\n| Air | $1299 |\n\
    | Pro | [spec](https://example.com/pro) |\n\n\
    See [source](https://example.com/a) and https://example.com/b.\n\n- one\n  - two\n";

const READBACK: &str = "## Findings\n\n| Model | Price |\n| --- | --- |\n| Air | $1299 |\n\
    | Pro | [spec](https://example.com/pro) |\n\n\
    See [source](https://example.com/a) and [https://example.com/b](https://example.com/b).\n\n\
    - one\n  - two";

pub(super) fn create(
    sim: &Sim,
    parent: &str,
    title: &str,
    markdown: &str,
) -> Result<Value, String> {
    run(
        sim,
        "notion_create_page",
        json!({ "parent_page_id": parent, "title": title, "markdown": markdown }),
    )
}

fn issues(out: &Value) -> Vec<String> {
    out["issues"]
        .as_array()
        .unwrap()
        .iter()
        .map(|issue| issue.as_str().unwrap().to_owned())
        .collect()
}

fn operations(sim: &Sim) -> Vec<Value> {
    let submitted = sim.requests("submitTransaction");
    assert_eq!(submitted.len(), 1, "one transaction per call");
    submitted[0]["transactions"][0]["operations"]
        .as_array()
        .unwrap()
        .clone()
}

#[test]
fn a_page_is_created_in_one_transaction_and_read_back() {
    let (sim, parent) = workspace();
    let out = create(&sim, &parent, "Report", MARKDOWN).unwrap();
    assert_eq!(out["verified"], true);
    assert_eq!(out["issues"], json!([]));
    assert_eq!(
        (out["written"].as_bool(), out["already_present"].as_bool()),
        (Some(true), Some(false))
    );
    assert_eq!(out["title"], "Report");
    assert_eq!(
        out["requested"],
        json!({ "blocks": 8, "tables": 1, "links": 3 })
    );
    assert_eq!(out["readback"]["title"], "Report");
    assert_eq!(out["readback"]["tables"], 1);
    assert_eq!(out["readback"]["links"], 3);
    assert_eq!(out["readback"]["markdown"], READBACK);
    let page = out["page_id"].as_str().unwrap();
    assert_eq!(
        out["url"],
        format!("https://www.notion.so/{}", page.replace('-', ""))
    );

    let body = &sim.requests("submitTransaction")[0];
    assert!(body["requestId"].as_str().is_some());
    assert_eq!(body["transactions"][0]["spaceId"], SPACE);
    assert_eq!(
        body["transactions"][0]["debug"],
        json!({ "userAction": "Sid.agent" })
    );
    let ops = operations(&sim);
    for op in &ops {
        assert_eq!(op["pointer"]["table"], "block");
        assert_eq!(op["pointer"]["spaceId"], SPACE);
        if op["command"] == "set" {
            assert_eq!(op["args"]["space_id"], SPACE);
            assert_eq!(op["args"]["alive"], true);
            assert_eq!(op["args"]["parent_table"], "block");
            assert_eq!(op["pointer"]["id"], op["args"]["id"]);
        }
    }
    // The page itself, then its attachment to the parent after the parent's last child.
    assert_eq!(ops[0]["command"], "set");
    assert_eq!(ops[0]["args"]["type"], "page");
    assert_eq!(ops[0]["args"]["id"], page);
    assert_eq!(ops[0]["args"]["parent_id"], parent);
    assert_eq!(ops[0]["args"]["properties"]["title"], json!([["Report"]]));
    assert_eq!(ops[0]["args"]["version"], 1);
    let attach = ops
        .iter()
        .find(|op| op["pointer"]["id"] == parent.as_str() && op["command"] == "listAfter")
        .expect("the page is attached to its parent");
    assert_eq!(attach["path"], json!(["content"]));
    assert_eq!(attach["args"], json!({ "after": uid(3), "id": page }));
    assert!(
        ops.iter()
            .any(|op| op["pointer"]["id"] == parent.as_str() && op["command"] == "update")
    );
    // Its four top-level blocks, chained: the first with nothing before it.
    let lists: Vec<&Value> = ops
        .iter()
        .filter(|op| op["pointer"]["id"] == page && op["command"] == "listAfter")
        .collect();
    assert_eq!(lists.len(), 4);
    assert_eq!(lists[0]["args"].as_object().unwrap().len(), 1);
    assert_eq!(lists[1]["args"]["after"], lists[0]["args"]["id"]);
    // The table: columns, a header, three rows each holding both columns.
    let table = ops
        .iter()
        .find(|op| op["args"]["type"] == "table")
        .expect("a table");
    let format = &table["args"]["format"];
    let columns = format["table_block_column_order"].as_array().unwrap();
    assert_eq!(columns.len(), 2);
    assert_eq!(
        (&format["table_block_column_header"], &format["table_width"]),
        (&json!(true), &json!(2))
    );
    let rows: Vec<&Value> = ops
        .iter()
        .filter(|op| op["args"]["type"] == "table_row")
        .collect();
    assert_eq!(rows.len(), 3);
    for row in rows {
        assert_eq!(row["args"]["parent_id"], table["args"]["id"]);
        let keys: Vec<&String> = row["args"]["properties"]
            .as_object()
            .unwrap()
            .keys()
            .collect();
        assert_eq!(keys.len(), 2);
        assert!(
            columns
                .iter()
                .all(|column| keys.iter().any(|key| *key == column.as_str().unwrap()))
        );
    }
    let mut ids: Vec<&str> = ops
        .iter()
        .filter(|op| op["command"] == "set")
        .map(|op| op["args"]["id"].as_str().unwrap())
        .collect();
    let all = ids.len();
    ids.sort_unstable();
    ids.dedup();
    assert_eq!(ids.len(), all, "every block has its own ID");
    assert_eq!(
        sim.block_of(&parent).unwrap()["content"],
        json!([uid(2), uid(3), page])
    );
}

#[test]
fn the_same_request_made_again_writes_nothing() {
    let (sim, parent) = workspace();
    let first = create(&sim, &parent, "Report", MARKDOWN).unwrap();
    let blocks = sim.blocks.borrow().len();
    let again = create(&sim, &parent, "Report", MARKDOWN).unwrap();
    assert_eq!(again["page_id"], first["page_id"]);
    assert_eq!(
        (
            again["written"].as_bool(),
            again["already_present"].as_bool()
        ),
        (Some(false), Some(true))
    );
    assert_eq!(again["verified"], true);
    assert!(
        again["note"]
            .as_str()
            .unwrap()
            .contains("nothing was written")
    );
    assert_eq!(sim.requests("submitTransaction").len(), 1);
    assert_eq!(sim.blocks.borrow().len(), blocks);
    let content = sim.block_of(&parent).unwrap()["content"].clone();
    assert_eq!(
        content
            .as_array()
            .unwrap()
            .iter()
            .filter(|id| **id == first["page_id"])
            .count(),
        1
    );
    // Another title or another body is another page.
    let other = create(&sim, &parent, "Report 2", MARKDOWN).unwrap();
    assert_ne!(other["page_id"], first["page_id"]);
    assert_eq!(sim.requests("submitTransaction").len(), 2);
    assert_eq!(
        sim.block_of(&parent).unwrap()["content"]
            .as_array()
            .unwrap()
            .len(),
        4
    );
}

#[test]
fn a_write_that_lost_the_table_says_so_and_a_retry_does_not_write_again() {
    let (sim, parent) = workspace();
    sim.drop_tables.set(true);
    let out = create(&sim, &parent, "Report", MARKDOWN).unwrap();
    assert_eq!(out["written"], true);
    assert_eq!(out["verified"], false);
    assert_eq!(
        issues(&out),
        ["Missing table of 3 row(s) and 2 column(s) starting \"Model\""],
        "exactly what is missing, and nothing that is there"
    );
    assert_eq!(out["readback"]["tables"], 0);
    assert!(
        out["readback"]["markdown"]
            .as_str()
            .unwrap()
            .contains("## Findings")
    );

    sim.drop_tables.set(false);
    let blocks = sim.blocks.borrow().len();
    let retry = create(&sim, &parent, "Report", MARKDOWN).unwrap();
    assert_eq!(
        sim.requests("submitTransaction").len(),
        1,
        "no second write"
    );
    assert_eq!(sim.blocks.borrow().len(), blocks);
    assert_eq!(retry["already_present"], true);
    assert_eq!(retry["verified"], false);
    assert_eq!(issues(&retry), issues(&out));
    assert!(retry["note"].as_str().unwrap().contains("notion_insert"));

    // Only what is missing is added, with notion_insert, and the page then has the one table.
    let table =
        "| Model | Price |\n|---|---|\n| Air | $1299 |\n| Pro | [spec](https://example.com/pro) |";
    let fixed = run(
        &sim,
        "notion_insert",
        json!({ "page_id": out["page_id"], "markdown": table, "position": "end" }),
    )
    .unwrap();
    assert_eq!(fixed["verified"], true, "{fixed}");
    assert_eq!(fixed["readback"]["tables"], 1);
    assert_eq!(
        fixed["readback"]["markdown"]
            .as_str()
            .unwrap()
            .matches("| Model | Price |")
            .count(),
        1
    );
}

#[test]
fn links_a_write_lost_are_named() {
    let (sim, parent) = workspace();
    sim.strip_links.set(true);
    let out = create(&sim, &parent, "Report", MARKDOWN).unwrap();
    assert_eq!(out["verified"], false);
    let found = issues(&out);
    assert!(
        found
            .iter()
            .any(|issue| issue.contains("lost 2 of its 2 link(s)")),
        "{found:?}"
    );
    assert!(
        found
            .iter()
            .any(|issue| issue.starts_with("The table of 3 row(s)")
                && issue.ends_with("lost 1 link(s)")),
        "{found:?}"
    );
    assert_eq!(out["readback"]["links"], 0);
}

#[test]
fn a_failed_write_asks_to_be_checked_before_it_is_retried_and_changes_nothing() {
    let (sim, parent) = workspace();
    *sim.fail_submit.borrow_mut() = Some("Notion returned HTTP 400 (ValidationError): bad".into());
    let error = create(&sim, &parent, "Report", MARKDOWN).unwrap_err();
    assert!(error.starts_with("Notion returned HTTP 400"), "{error}");
    assert!(
        error.ends_with(
            "Read the destination to check whether the write took effect before retrying."
        ),
        "{error}"
    );
    assert_eq!(
        sim.block_of(&parent).unwrap()["content"],
        json!([uid(2), uid(3)])
    );
    assert_eq!(
        sim.requests("submitTransaction").len(),
        1,
        "never sent again by itself"
    );
    assert_eq!(sim.requests("loadPageChunk").len(), 0);

    // An error that comes back with a 200.
    struct Refuses(Sim);
    impl Transport for Refuses {
        fn post(&self, endpoint: &str, body: &Value) -> Result<Value, String> {
            if endpoint == "submitTransaction" {
                return Ok(
                    json!({ "errorId": "e1", "name": "ValidationError", "message": "nope" }),
                );
            }
            self.0.post(endpoint, body)
        }
    }
    let (inner, parent) = workspace();
    let args = json!({ "parent_page_id": parent, "title": "T", "markdown": "text" });
    let error = call(&Refuses(inner), "notion_create_page", &args).unwrap_err();
    assert!(
        error.starts_with("submitTransaction answered ValidationError: nope"),
        "{error}"
    );
    assert!(error.ends_with("before retrying."), "{error}");
}

#[test]
fn a_write_that_cannot_be_read_back_is_not_called_verified() {
    struct Blind(Sim);
    impl Transport for Blind {
        fn post(&self, endpoint: &str, body: &Value) -> Result<Value, String> {
            if endpoint == "loadPageChunk" {
                return Err("Notion returned HTTP 502.".into());
            }
            self.0.post(endpoint, body)
        }
    }
    let (inner, parent) = workspace();
    let args = json!({ "parent_page_id": parent, "title": "T", "markdown": "text" });
    let out = call(&Blind(inner), "notion_create_page", &args).unwrap();
    assert_eq!(out["written"], true);
    assert_eq!(out["verified"], false);
    assert_eq!(
        issues(&out),
        ["The readback failed: Notion returned HTTP 502."]
    );
    assert_eq!(out["readback"], Value::Null);
}

#[test]
fn a_request_that_cannot_be_written_is_refused_before_anything_is_asked() {
    let (sim, parent) = workspace();
    let huge = "x".repeat(48_001);
    for (parent_page, title, markdown) in [
        ("../users/me", "T", "text"),
        (parent.as_str(), "  ", "text"),
        (parent.as_str(), "T", " \n "),
        (parent.as_str(), "T", huge.as_str()),
    ] {
        assert!(
            create(&sim, parent_page, title, markdown).is_err(),
            "{parent_page}/{title}"
        );
    }
    let blocks = "paragraph\n\n".repeat(501);
    assert!(
        create(&sim, &parent, "T", &blocks)
            .unwrap_err()
            .contains("more than 500 blocks")
    );
    assert!(sim.log.borrow().is_empty());
}

#[test]
fn only_a_page_in_reach_takes_a_child() {
    let (sim, parent) = workspace();
    let error = create(&sim, &uid(2), "T", "text").unwrap_err();
    assert!(
        error.contains("is a text block. Give the ID of a page."),
        "{error}"
    );
    let error = create(&sim, &uid(50), "T", "text").unwrap_err();
    assert!(error.contains("visible to this session"), "{error}");
    let mut trashed = sim.block_of(&parent).unwrap();
    trashed["alive"] = json!(false);
    sim.add(&parent, trashed);
    assert!(
        create(&sim, &parent, "T", "text")
            .unwrap_err()
            .contains("in the trash")
    );
    let mut homeless = block(&uid(60), "page", &uid(99), json!([["No space"]]), &[]);
    homeless.as_object_mut().unwrap().remove("space_id");
    sim.add(&uid(60), homeless);
    let error = create(&sim, &uid(60), "T", "text").unwrap_err();
    assert!(
        error.starts_with("The page record has no space_id (keys: id, type, parent_id,"),
        "{error}"
    );
    assert!(sim.requests("submitTransaction").is_empty());

    let odd = Canned(Ok(json!({ "unexpected": 1 })));
    let args = json!({ "parent_page_id": parent, "title": "T", "markdown": "text" });
    let error = call(&odd, "notion_create_page", &args).unwrap_err();
    assert_eq!(
        error,
        "syncRecordValuesMain answered without recordMap (keys: unexpected)"
    );
}
