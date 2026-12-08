use serde_json::{Value, json};

use super::super::args::page_url;
use super::{
    run,
    sim::{Sim, block, uid},
};

/// A database page, its collection and two rows; the canned answer to `queryCollection`.
pub(super) fn tasks() -> (Sim, String, String, String) {
    let sim = Sim::default();
    let (database, collection, view, one, two) = (uid(1), uid(2), uid(3), uid(10), uid(11));
    let mut page = block(&database, "collection_view_page", &uid(99), json!([]), &[]);
    page["collection_id"] = json!(collection);
    page["view_ids"] = json!([view]);
    sim.add(&database, page);
    let schema = json!({ "title": { "name": "Name", "type": "title" }, "st": { "name": "Status", "type": "select" } });
    let record = json!({ "id": collection, "name": [["Tasks"]], "schema": schema,
        "parent_id": database, "parent_table": "block" });
    sim.collections
        .borrow_mut()
        .insert(collection.clone(), record.clone());
    let row = |id: &str, title: &str, status: &str| {
        let mut row = block(id, "page", &collection, json!([[title]]), &[]);
        row["parent_table"] = json!("collection");
        row["properties"]["st"] = json!([[status]]);
        row["created_time"] = json!(1_796_639_400_000_i64);
        row
    };
    sim.add(&one, row(&one, "Task one", "Done"));
    sim.add(&two, row(&two, "Task two", "Open"));
    let wrap = |value: Value| json!({ "value": { "value": value, "role": "editor" } });
    *sim.query.borrow_mut() = Some(json!({
        "result": { "type": "reducer", "reducerResults": { "collection_group_results": {
            "type": "results", "blockIds": [one, two], "total": 2 } } },
        "recordMap": {
            "block": { one.clone(): wrap(sim.block_of(&one).unwrap()), two.clone(): wrap(sim.block_of(&two).unwrap()) },
            "collection": { collection.clone(): wrap(record) },
        },
    }));
    (sim, database, collection, view)
}

#[test]
fn a_database_is_read_through_its_first_view() {
    let (sim, database, collection, view) = tasks();
    let out = run(&sim, "notion_query", json!({ "data_source_id": database })).unwrap();
    let tables: Vec<Value> = sim.requests("syncRecordValuesMain");
    assert_eq!(
        tables.len(),
        1,
        "a database's own ID is read with the block request alone"
    );
    assert_eq!(
        tables[0]["requests"],
        json!([{ "table": "block", "id": database, "version": -1 }])
    );
    assert_eq!(out["total"], 2);
    assert_eq!(out["next_cursor"], Value::Null);
    assert!(out.get("note").is_none());
    assert_eq!(
        out["rows"][0],
        json!({ "id": uid(10), "title": "Task one", "url": page_url(&uid(10)),
            "properties": { "Name": "Task one", "Status": "Done" } })
    );
    assert_eq!(out["rows"].as_array().unwrap().len(), 2);
    let body = &sim.requests("queryCollection")[0];
    assert_eq!(body["collection"], json!({ "id": collection }));
    assert_eq!(body["collectionView"], json!({ "id": view }));
    assert_eq!(
        body["source"],
        json!({ "type": "collection", "id": collection })
    );
    assert_eq!(body["loader"]["type"], "reducer");
    assert_eq!(
        body["loader"]["reducers"]["collection_group_results"]["limit"],
        100
    );
    assert_eq!(body["loader"]["searchQuery"], "");
}

#[test]
fn a_database_is_found_from_its_collection_id_too() {
    let (sim, _, collection, view) = tasks();
    let out = run(
        &sim,
        "notion_query",
        json!({ "data_source_id": collection }),
    )
    .unwrap();
    assert_eq!(out["rows"].as_array().unwrap().len(), 2);
    assert_eq!(
        sim.requests("queryCollection")[0]["collectionView"]["id"],
        view
    );
}

#[test]
fn the_filter_is_applied_to_the_rows_read() {
    let (sim, database, _, _) = tasks();
    let rows = |filter: Value| -> Vec<String> {
        let out = run(
            &sim,
            "notion_query",
            json!({ "data_source_id": database, "filter": filter }),
        )
        .unwrap();
        out["rows"]
            .as_array()
            .unwrap()
            .iter()
            .map(|row| row["title"].as_str().unwrap().to_owned())
            .collect()
    };
    assert_eq!(
        rows(json!({ "property": "Status", "equals": "Done" })),
        ["Task one"]
    );
    assert_eq!(
        rows(json!({ "property": "status", "select": { "equals": "open" } })),
        ["Task two"]
    );
    assert_eq!(
        rows(json!({ "property": "Name", "contains": "two" })),
        ["Task two"]
    );
    assert_eq!(
        rows(json!({ "property": "Status", "does_not_equal": "Done" })),
        ["Task two"]
    );
    assert_eq!(
        rows(json!({ "property": "Name", "starts_with": "Task o" })),
        ["Task one"]
    );
    assert_eq!(
        rows(json!({ "property": "Status", "is_empty": true })),
        Vec::<String>::new()
    );
    assert_eq!(
        rows(json!({ "property": "Status", "is_not_empty": true })).len(),
        2
    );
    assert_eq!(rows(json!({ "contains": "open" })), ["Task two"]);
    // A filter reads more rows to apply itself to.
    let bodies = sim.requests("queryCollection");
    assert!(
        bodies
            .iter()
            .all(|body| body["loader"]["reducers"]["collection_group_results"]["limit"] == 100)
    );
    for bad in [
        json!({ "foo": 1 }),
        json!("text"),
        json!({ "property": "x", "equals": [1] }),
    ] {
        let error = run(
            &sim,
            "notion_query",
            json!({ "data_source_id": database, "filter": bad }),
        )
        .unwrap_err();
        assert!(error.starts_with("Unsupported filter"), "{error}");
    }
}

#[test]
fn a_database_says_when_it_read_only_some_rows_and_what_is_not_a_database() {
    let (sim, database, _, _) = tasks();
    let mut answer = sim.query.borrow().clone().unwrap();
    answer["result"]["reducerResults"]["collection_group_results"]["total"] = json!(40);
    *sim.query.borrow_mut() = Some(answer);
    let out = run(&sim, "notion_query", json!({ "data_source_id": database })).unwrap();
    assert_eq!(out["note"], "Only the first 2 rows were read.");

    // The page of rows says there is more, with no count.
    let mut answer = sim.query.borrow().clone().unwrap();
    let reducer = &mut answer["result"]["reducerResults"]["collection_group_results"];
    reducer.as_object_mut().unwrap().remove("total");
    reducer["hasMore"] = json!(true);
    *sim.query.borrow_mut() = Some(answer);
    let out = run(&sim, "notion_query", json!({ "data_source_id": database })).unwrap();
    assert_eq!(out["note"], "Only the first 2 rows were read.");
    assert!(out.get("total").is_none());

    let error = run(&sim, "notion_query", json!({ "data_source_id": uid(10) })).unwrap_err();
    assert!(error.contains("is a page block, not a database"), "{error}");
    let error = run(&sim, "notion_query", json!({ "data_source_id": uid(77) })).unwrap_err();
    assert!(error.contains("visible to this session"), "{error}");
    *sim.query.borrow_mut() = Some(json!({ "result": {} }));
    let error = run(&sim, "notion_query", json!({ "data_source_id": database })).unwrap_err();
    assert!(
        error.starts_with("queryCollection answered without result.reducerResults"),
        "{error}"
    );
}

#[test]
fn page_properties_carry_the_names_the_collection_gives_them() {
    let (sim, _, collection, _) = tasks();
    let out = run(
        &sim,
        "notion_page",
        json!({ "page_id": uid(10), "view": "properties" }),
    )
    .unwrap();
    assert_eq!(
        out["properties"],
        json!({ "Name": "Task one", "Status": "Done" })
    );
    assert_eq!(out["title"], "Task one");
    assert_eq!(out["type"], "page");
    assert_eq!(out["parent_id"], collection);
    assert_eq!(out["parent_table"], "collection");
    assert_eq!(out["created_time"], "2026-12-07T10:30:00Z");
    assert_eq!(out["last_edited_time"], Value::Null);
    // A collection that cannot be read leaves the fields under their own keys.
    sim.collections.borrow_mut().clear();
    let out = run(
        &sim,
        "notion_page",
        json!({ "page_id": uid(10), "view": "properties" }),
    )
    .unwrap();
    assert_eq!(
        out["properties"],
        json!({ "title": "Task one", "st": "Done" })
    );
}
