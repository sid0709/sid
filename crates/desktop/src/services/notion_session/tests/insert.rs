use serde_json::{Value, json};

use super::{
    create::MARKDOWN,
    run,
    sim::{Sim, block, uid, workspace},
};

fn insert(sim: &Sim, page: &str, markdown: &str, position: &str) -> Result<Value, String> {
    run(
        sim,
        "notion_insert",
        json!({ "page_id": page, "markdown": markdown, "position": position }),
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

fn content(sim: &Sim, id: &str) -> Vec<String> {
    sim.block_of(id).unwrap()["content"]
        .as_array()
        .unwrap()
        .iter()
        .map(|id| id.as_str().unwrap().to_owned())
        .collect()
}

fn ops(sim: &Sim) -> Vec<Value> {
    sim.requests("submitTransaction")[0]["transactions"][0]["operations"]
        .as_array()
        .unwrap()
        .clone()
}

#[test]
fn a_section_goes_after_the_last_child_in_order() {
    let (sim, parent) = workspace();
    let out = insert(&sim, &parent, "First\n\nSecond", "end").unwrap();
    assert_eq!(out["verified"], true);
    assert_eq!(out["written"], true);
    assert_eq!(
        out["readback"]["markdown"],
        "old one\n\nold two\n\nFirst\n\nSecond"
    );
    let found = content(&sim, &parent);
    assert_eq!(found.len(), 4);
    assert_eq!(found[..2], [uid(2), uid(3)]);
    let lists: Vec<Value> = ops(&sim)
        .into_iter()
        .filter(|op| op["pointer"]["id"] == parent.as_str() && op["command"] == "listAfter")
        .collect();
    assert_eq!(lists[0]["args"], json!({ "after": uid(3), "id": found[2] }));
    assert_eq!(
        lists[1]["args"],
        json!({ "after": found[2], "id": found[3] })
    );
    assert!(
        ops(&sim)
            .iter()
            .any(|op| op["command"] == "update" && op["pointer"]["id"] == parent.as_str())
    );
}

#[test]
fn a_section_goes_before_the_first_child_in_order() {
    let (sim, parent) = workspace();
    let out = insert(&sim, &parent, "First\n\nSecond", "start").unwrap();
    assert_eq!(out["verified"], true, "{out}");
    assert_eq!(
        out["readback"]["markdown"],
        "First\n\nSecond\n\nold one\n\nold two"
    );
    let found = content(&sim, &parent);
    assert_eq!(found[2..], [uid(2), uid(3)]);
    let befores: Vec<Value> = ops(&sim)
        .into_iter()
        .filter(|op| op["command"] == "listBefore")
        .collect();
    assert_eq!(befores.len(), 2);
    assert!(befores.iter().all(|op| op["args"]["before"] == uid(2)));
    assert!(befores.iter().all(|op| op["path"] == json!(["content"])));
}

#[test]
fn a_page_with_no_children_takes_the_section_from_nothing() {
    for position in ["start", "end"] {
        let sim = Sim::default();
        let page = uid(1);
        sim.add(
            &page,
            block(&page, "page", &uid(99), json!([["Empty"]]), &[]),
        );
        sim.blocks
            .borrow_mut()
            .get_mut(&page)
            .unwrap()
            .as_object_mut()
            .unwrap()
            .remove("content");
        let out = insert(&sim, &page, "- a\n- b", position).unwrap();
        assert_eq!(out["verified"], true, "{position}: {out}");
        let lists: Vec<Value> = ops(&sim)
            .into_iter()
            .filter(|op| op["pointer"]["id"] == page.as_str() && op["command"] == "listAfter")
            .collect();
        assert_eq!(
            lists[0]["args"].as_object().unwrap().len(),
            1,
            "{position}: nothing to follow"
        );
        assert_eq!(lists[1]["args"]["after"], lists[0]["args"]["id"]);
        assert_eq!(out["readback"]["markdown"], "- a\n- b");
    }
}

#[test]
fn the_same_insert_made_again_writes_nothing() {
    let (sim, parent) = workspace();
    let first = insert(&sim, &parent, "First\n\nSecond", "end").unwrap();
    let blocks = sim.blocks.borrow().len();
    let order = content(&sim, &parent);
    let again = insert(&sim, &parent, "First\n\nSecond", "end").unwrap();
    assert_eq!(
        (
            again["written"].as_bool(),
            again["already_present"].as_bool()
        ),
        (Some(false), Some(true))
    );
    assert_eq!(again["verified"], true);
    assert_eq!(again["readback"], first["readback"]);
    assert_eq!(sim.requests("submitTransaction").len(), 1);
    assert_eq!(sim.blocks.borrow().len(), blocks);
    assert_eq!(content(&sim, &parent), order);
    // The same words at the other end are another section.
    insert(&sim, &parent, "First\n\nSecond", "start").unwrap();
    assert_eq!(sim.requests("submitTransaction").len(), 2);
    assert_eq!(content(&sim, &parent).len(), 6);
}

#[test]
fn a_table_and_its_links_are_checked_in_an_insert_and_a_lost_table_is_named() {
    let (sim, parent) = workspace();
    let out = insert(&sim, &parent, MARKDOWN, "end").unwrap();
    assert_eq!(out["verified"], true, "{out}");
    assert_eq!(out["readback"]["tables"], 1);
    assert_eq!(out["readback"]["links"], 3);

    let (sim, parent) = workspace();
    sim.drop_tables.set(true);
    let out = insert(&sim, &parent, MARKDOWN, "end").unwrap();
    assert_eq!(out["verified"], false);
    assert_eq!(
        issues(&out),
        ["Missing table of 3 row(s) and 2 column(s) starting \"Model\""]
    );
}

#[test]
fn blocks_that_did_not_land_where_asked_are_reported() {
    let (sim, parent) = workspace();
    sim.ignore_before.set(true);
    let out = insert(&sim, &parent, "First\n\nSecond", "start").unwrap();
    assert_eq!(out["verified"], false);
    assert_eq!(
        issues(&out),
        ["The inserted blocks are not at the start of the page"]
    );
}

#[test]
fn an_insert_that_cannot_be_made_is_refused() {
    let (sim, parent) = workspace();
    for (page, markdown, position) in [
        (parent.as_str(), "text", "middle"),
        (parent.as_str(), "  ", "end"),
        ("../users/me", "text", "end"),
    ] {
        assert!(
            insert(&sim, page, markdown, position).is_err(),
            "{page}/{markdown}/{position}"
        );
    }
    assert!(
        run(
            &sim,
            "notion_insert",
            json!({ "page_id": parent, "markdown": "x" })
        )
        .is_err()
    );
    assert!(sim.log.borrow().is_empty());
    let error = insert(&sim, &uid(2), "text", "end").unwrap_err();
    assert!(
        error.contains("is a text block. Give the ID of a page."),
        "{error}"
    );
    let error = insert(&sim, &uid(50), "text", "end").unwrap_err();
    assert!(error.contains("visible to this session"), "{error}");
    assert!(sim.requests("submitTransaction").is_empty());
}
