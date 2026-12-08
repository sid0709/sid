//! `notion_replace`: a run takes back its own words, and nothing else.

use serde_json::{Value, json};

use super::super::{Run, call_in};
use super::{
    run,
    sim::{SPACE, Sim, WRITE, uid, workspace},
};

fn insert(sim: &Sim, page: &str, markdown: &str) {
    let out = run(
        sim,
        "notion_insert",
        json!({ "page_id": page, "markdown": markdown, "position": "end" }),
    )
    .unwrap();
    assert_eq!(out["verified"], true, "{out}");
}

fn replace(sim: &Sim, page: &str, old: &str, new: &str) -> Result<Value, String> {
    call_in(
        sim,
        "notion_replace",
        &json!({ "page_id": page, "old": old, "new": new }),
        &Run::begun_now(),
    )
}

fn markdown(sim: &Sim, page: &str) -> String {
    run(
        sim,
        "notion_page",
        json!({ "page_id": page, "view": "markdown" }),
    )
    .unwrap()["markdown"]
        .as_str()
        .unwrap()
        .to_owned()
}

/// The block (alive or in the trash) whose title is `words`.
fn titled(sim: &Sim, words: &str) -> Option<Value> {
    sim.blocks
        .borrow()
        .values()
        .find(|block| block["properties"]["title"][0][0] == words)
        .cloned()
}

fn writes(sim: &Sim) -> usize {
    sim.requests(WRITE).len()
}

#[test]
fn a_line_this_run_wrote_is_replaced_where_it_stood() {
    let (sim, page) = workspace();
    insert(&sim, &page, "First\n\nSecond\n\nThird");
    let before = titled(&sim, "Second").unwrap();
    let out = replace(&sim, &page, "Second", "2nd").unwrap();
    assert_eq!(out["verified"], true, "{out}");
    assert_eq!(out["written"], true);
    assert_eq!(out["removed_blocks"], 1);
    assert_eq!(
        markdown(&sim, &page),
        "old one\n\nold two\n\nFirst\n\n2nd\n\nThird"
    );
    // What was there is in the trash, not left beside the new line.
    assert_eq!(
        sim.block_of(before["id"].as_str().unwrap()).unwrap()["alive"],
        false
    );
    assert_eq!(
        out["readback"]["markdown"],
        "old one\n\nold two\n\nFirst\n\n2nd\n\nThird"
    );
}

#[test]
fn the_change_is_sent_as_the_web_app_sends_a_deleted_block() {
    let (sim, page) = workspace();
    insert(&sim, &page, "First\n\nSecond");
    let gone = titled(&sim, "Second").unwrap()["id"]
        .as_str()
        .unwrap()
        .to_owned();
    replace(&sim, &page, "Second", "2nd").unwrap();
    let ops = sim.requests(WRITE)[1]["transactions"][0]["operations"]
        .as_array()
        .unwrap()
        .clone();
    let has = |command: &str, id: &str, path: Value, args: &dyn Fn(&Value) -> bool| {
        ops.iter().any(|op| {
            op["command"] == command
                && op["pointer"]["id"] == id
                && op["path"] == path
                && args(&op["args"])
        })
    };
    assert!(has("update", &gone, json!([]), &|args| args["alive"] == false));
    assert!(has(
        "listRemove",
        &page,
        json!(["content"]),
        &|args| args["id"] == gone.as_str()
    ));
    // The new line goes in before the one it replaces, and the page is noted as edited.
    assert!(has(
        "listBefore",
        &page,
        json!(["content"]),
        &|args| args["before"] == gone.as_str()
    ));
    assert!(has("update", &page, json!([]), &|args| args
        .get("last_edited_time")
        .is_some()));
    assert!(ops.iter().all(|op| op["pointer"]["spaceId"] == SPACE));
}

#[test]
fn text_that_was_on_the_page_before_the_run_is_left_alone() {
    let (sim, page) = workspace();
    let error = replace(&sim, &page, "old one", "changed").unwrap_err();
    assert!(error.contains("before this run began"), "{error}");
    assert!(error.contains("notion_insert"), "{error}");
    assert_eq!(writes(&sim), 0);
    assert_eq!(markdown(&sim, &page), "old one\n\nold two");
}

#[test]
fn a_word_of_a_heading_is_changed_and_the_heading_stays_one() {
    let (sim, page) = workspace();
    insert(&sim, &page, "# 작업 완료\n\n본문");
    let out = replace(&sim, &page, "작업 완료", "작업 완료 (부분)").unwrap();
    assert_eq!(out["verified"], true, "{out}");
    assert_eq!(
        markdown(&sim, &page),
        "old one\n\nold two\n\n# 작업 완료 (부분)\n\n본문"
    );
    assert_eq!(titled(&sim, "작업 완료 (부분)").unwrap()["type"], "header");
}

#[test]
fn what_a_block_says_around_the_text_is_kept() {
    let (sim, page) = workspace();
    insert(&sim, &page, "Result: partial, 4 of 6 checked.");
    replace(&sim, &page, "partial, 4 of 6", "complete, 6 of 6").unwrap();
    assert_eq!(
        markdown(&sim, &page),
        "old one\n\nold two\n\nResult: complete, 6 of 6 checked."
    );
}

#[test]
fn blocks_one_after_another_are_taken_out_with_an_empty_new() {
    let (sim, page) = workspace();
    insert(&sim, &page, "A\n\nB\n\nC");
    let out = replace(&sim, &page, "B\n\nC", "").unwrap();
    assert_eq!(out["verified"], true, "{out}");
    assert_eq!(out["removed_blocks"], 2);
    assert_eq!(out["requested"]["blocks"], 0);
    assert_eq!(markdown(&sim, &page), "old one\n\nold two\n\nA");
}

#[test]
fn the_spacing_of_the_old_text_does_not_matter() {
    let (sim, page) = workspace();
    insert(&sim, &page, "- first item\n- second item");
    replace(
        &sim,
        &page,
        "-   first item  \n\n -  second   item",
        "- only item",
    )
    .unwrap();
    assert_eq!(markdown(&sim, &page), "old one\n\nold two\n\n- only item");
}

#[test]
fn text_found_twice_or_not_at_all_is_not_replaced() {
    let (sim, page) = workspace();
    insert(&sim, &page, "same\n\nsame\n\nother");
    let twice = replace(&sim, &page, "same", "x").unwrap_err();
    assert!(twice.contains("2 times"), "{twice}");
    let none = replace(&sim, &page, "absent", "x").unwrap_err();
    assert!(none.contains("not on the page"), "{none}");
    assert_eq!(writes(&sim), 1, "only the insert was written");
    // More of the words around it find it once.
    replace(&sim, &page, "same\n\nother", "x").unwrap();
    assert_eq!(markdown(&sim, &page), "old one\n\nold two\n\nsame\n\nx");
}

#[test]
fn a_table_cell_is_changed_and_the_table_stays_a_table() {
    let (sim, page) = workspace();
    insert(&sim, &page, "| a | b |\n| --- | --- |\n| 1 | 2 |");
    let out = replace(&sim, &page, "| 1 | 2 |", "| 1 | 3 |").unwrap();
    assert_eq!(out["verified"], true, "{out}");
    assert_eq!(out["readback"]["tables"], 1);
    assert_eq!(
        markdown(&sim, &page),
        "old one\n\nold two\n\n| a | b |\n| --- | --- |\n| 1 | 3 |"
    );
    // The rows of the table that went are in the trash with it.
    let rows = sim
        .blocks
        .borrow()
        .values()
        .filter(|block| block["type"] == "table_row" && block["alive"] == false)
        .count();
    assert_eq!(rows, 2);
}

#[test]
fn the_same_replacement_made_again_writes_nothing() {
    let (sim, page) = workspace();
    insert(&sim, &page, "First\n\nSecond");
    replace(&sim, &page, "Second", "2nd").unwrap();
    assert_eq!(writes(&sim), 2);
    let again = replace(&sim, &page, "Second", "2nd").unwrap();
    assert_eq!(again["already_present"], true);
    assert_eq!(again["written"], false);
    assert_eq!(again["verified"], true);
    assert_eq!(writes(&sim), 2, "nothing was written the second time");
    assert_eq!(markdown(&sim, &page), "old one\n\nold two\n\nFirst\n\n2nd");
}

#[test]
fn a_child_page_is_never_taken_out_with_the_text_around_it() {
    let (sim, page) = workspace();
    insert(&sim, &page, "Before");
    let child = uid(50);
    sim.add(
        &child,
        json!({
            "id": child, "type": "page", "parent_id": page, "parent_table": "block", "alive": true,
            "space_id": SPACE, "properties": { "title": [["Sub page"]] },
            "created_time": 4_000_000_000_000_u64,
        }),
    );
    sim.blocks.borrow_mut().get_mut(&page).unwrap()["content"]
        .as_array_mut()
        .unwrap()
        .push(json!(child));
    let error = replace(&sim, &page, "Before\n\n[Sub page]", "x").unwrap_err();
    assert!(error.contains("page block"), "{error}");
    assert_eq!(writes(&sim), 1, "only the insert was written");
    assert_eq!(sim.block_of(&child).unwrap()["alive"], true);
}

#[test]
fn one_block_from_before_the_run_stops_the_whole_replacement() {
    let (sim, page) = workspace();
    insert(&sim, &page, "A\n\nB");
    let old = titled(&sim, "B").unwrap()["id"]
        .as_str()
        .unwrap()
        .to_owned();
    sim.blocks.borrow_mut().get_mut(&old).unwrap()["created_time"] = json!(1);
    let error = replace(&sim, &page, "A\n\nB", "x").unwrap_err();
    assert!(error.contains("before this run began"), "{error}");
    assert_eq!(writes(&sim), 1);
    assert_eq!(markdown(&sim, &page), "old one\n\nold two\n\nA\n\nB");
}

#[test]
fn a_run_that_began_at_no_known_time_may_change_what_a_page_holds() {
    // `call` is the older way in, with no moment for the run: it takes a block with no time as the run's.
    let (sim, page) = workspace();
    let out = run(
        &sim,
        "notion_replace",
        json!({ "page_id": page, "old": "old one", "new": "new one" }),
    )
    .unwrap();
    assert_eq!(out["verified"], true, "{out}");
    assert_eq!(markdown(&sim, &page), "new one\n\nold two");
}

#[test]
fn a_call_with_no_new_text_or_no_page_is_refused_before_anything_is_read() {
    let (sim, page) = workspace();
    for args in [
        json!({ "page_id": page, "old": "old one" }),
        json!({ "page_id": page, "old": "old one", "new": 5 }),
        json!({ "page_id": page, "old": "  ", "new": "x" }),
        json!({ "page_id": "not an id", "old": "old one", "new": "x" }),
    ] {
        assert!(run(&sim, "notion_replace", args).is_err());
    }
    assert!(sim.log.borrow().is_empty());
}
