use serde_json::{Value, json};

use super::super::args::page_url;
use super::{
    run,
    sim::{Sim, block, uid},
};

fn page_record(id: &str, title: &str, edited: i64) -> Value {
    json!({ "value": { "value": {
        "id": id, "type": "page", "alive": true,
        "properties": { "title": [[title]] }, "last_edited_time": edited,
    }, "role": "editor" } })
}

/// `getSpaces` answers keyed by user, one space in each envelope.
fn spaces() -> Value {
    json!({ "user-1": {
        "notion_user": { "user-1": { "value": { "value": { "id": "user-1", "name": "Robin" } } } },
        "space": {
            "space-a": { "value": { "value": { "id": "space-a", "name": "Team" }, "role": "editor" } },
            "space-b": { "value": { "id": "space-b", "name": "Home" } },
        },
    } })
}

fn found(ids: &[String], title: &str) -> Value {
    let records: serde_json::Map<String, Value> = ids
        .iter()
        .map(|id| (id.clone(), page_record(id, title, 1_796_639_400_000)))
        .collect();
    let hits: Vec<Value> = ids
        .iter()
        .map(|id| json!({ "id": id, "isNavigable": true }))
        .collect();
    json!({ "results": hits, "recordMap": { "block": records }, "total": ids.len() })
}

#[test]
fn a_search_asks_each_space_and_lists_pages_only() {
    let sim = Sim::default();
    *sim.spaces.borrow_mut() = spaces();
    let (weekly, home, note) = (uid(1), uid(2), uid(3));
    let text = json!({ "value": { "value": { "id": note, "type": "text", "alive": true,
        "properties": { "title": [["a note"]] } } } });
    let mut team = found(std::slice::from_ref(&weekly), "Weekly report");
    team["results"]
        .as_array_mut()
        .unwrap()
        .extend([json!({ "id": note }), json!({ "id": uid(9) })]);
    team["recordMap"]["block"][&note] = text;
    sim.searches.borrow_mut().insert("space-a".into(), Ok(team));
    sim.searches.borrow_mut().insert(
        "space-b".into(),
        Ok(found(std::slice::from_ref(&home), "Home plan")),
    );

    let out = run(&sim, "notion_search", json!({ "query": "report" })).unwrap();
    assert_eq!(
        out["results"],
        json!([
            { "id": weekly, "title": "Weekly report", "url": page_url(&weekly), "type": "page",
              "space": "Team", "last_edited_time": "2026-12-07T10:30:00Z" },
            { "id": home, "title": "Home plan", "url": page_url(&home), "type": "page",
              "space": "Home", "last_edited_time": "2026-12-07T10:30:00Z" },
        ])
    );
    assert_eq!(
        out["spaces"],
        json!([{ "id": "space-a", "name": "Team" }, { "id": "space-b", "name": "Home" }])
    );
    assert_eq!(out["next_cursor"], Value::Null);
    assert!(out.get("warnings").is_none());
    assert_eq!(sim.requests("getSpaces"), [json!({})]);
    let searches = sim.requests("search");
    assert_eq!(searches.len(), 2);
    assert_eq!(searches[0]["type"], "BlocksInSpace");
    assert_eq!(searches[0]["spaceId"], "space-a");
    assert_eq!(searches[0]["query"], "report");
    assert_eq!(searches[0]["source"], "quick_find");
    assert_eq!(searches[0]["sort"], json!({ "field": "relevance" }));
    assert_eq!(searches[0]["filters"]["ancestors"], json!([]));
}

#[test]
fn an_empty_query_lists_what_was_edited_last_and_a_cursor_is_taken() {
    let sim = Sim::default();
    *sim.spaces.borrow_mut() = spaces();
    sim.searches
        .borrow_mut()
        .insert("space-a".into(), Ok(found(&[uid(1)], "Recent")));
    sim.searches
        .borrow_mut()
        .insert("space-b".into(), Ok(found(&[], "")));
    let out = run(&sim, "notion_search", json!({ "cursor": "x" })).unwrap();
    assert_eq!(out["results"].as_array().unwrap().len(), 1);
    assert_eq!(
        sim.requests("search")[0]["sort"],
        json!({ "field": "lastEdited", "direction": "desc" })
    );
    assert_eq!(sim.requests("search")[0]["query"], "");
    assert!(run(&sim, "notion_search", json!({ "query": 5 })).is_err());
}

#[test]
fn a_search_lists_all_it_found_and_a_failing_space_is_reported_not_fatal() {
    let sim = Sim::default();
    *sim.spaces.borrow_mut() = spaces();
    let many: Vec<String> = (100..130).map(uid).collect();
    sim.searches
        .borrow_mut()
        .insert("space-a".into(), Ok(found(&many, "Page")));
    sim.searches
        .borrow_mut()
        .insert("space-b".into(), Ok(found(&[], "")));
    let out = run(&sim, "notion_search", json!({ "query": "p" })).unwrap();
    assert_eq!(out["results"].as_array().unwrap().len(), 30);
    assert_eq!(
        sim.requests("search").len(),
        2,
        "thirty were found in the first space, and the second is asked all the same"
    );

    sim.log.borrow_mut().clear();
    sim.searches
        .borrow_mut()
        .insert("space-a".into(), Err("Notion returned HTTP 500.".into()));
    sim.searches
        .borrow_mut()
        .insert("space-b".into(), Ok(found(&[uid(1)], "Home")));
    let out = run(&sim, "notion_search", json!({ "query": "p" })).unwrap();
    assert_eq!(out["results"].as_array().unwrap().len(), 1);
    assert_eq!(out["warnings"], json!(["Team: Notion returned HTTP 500."]));

    sim.searches
        .borrow_mut()
        .insert("space-b".into(), Err("Notion returned HTTP 503.".into()));
    assert_eq!(
        run(&sim, "notion_search", json!({})).unwrap_err(),
        "Notion returned HTTP 503."
    );
}

/// A run of 2026-12-07 searched a workspace for its target and never reached it: the first of two spaces, a large one, filled the
/// twenty places of the list, and the second, where the pages were, was not asked. The list is not cut now, and each space still has
/// its share at the head of it: the results come one from each space in turn.
#[test]
fn a_large_space_does_not_take_the_whole_list_from_the_others() {
    let sim = Sim::default();
    *sim.spaces.borrow_mut() = spaces();
    let big: Vec<String> = (100..140).map(uid).collect();
    let small = [uid(1), uid(2), uid(3)];
    sim.searches
        .borrow_mut()
        .insert("space-a".into(), Ok(found(&big, "Interview")));
    sim.searches
        .borrow_mut()
        .insert("space-b".into(), Ok(found(&small, "Benchmark")));
    let out = run(&sim, "notion_search", json!({ "query": "benchmark" })).unwrap();
    let results = out["results"].as_array().unwrap();
    assert_eq!(results.len(), 43);
    let ids: Vec<&str> = results
        .iter()
        .map(|item| item["id"].as_str().unwrap())
        .collect();
    for id in &small {
        assert!(
            ids[..6].contains(&id.as_str()),
            "the small space's page {id} is among the first six: {ids:?}"
        );
    }
    // One from each space in turn: the small space's pages come early, not after the large one's.
    assert_eq!(
        &ids[..4],
        &[
            big[0].as_str(),
            small[0].as_str(),
            big[1].as_str(),
            small[1].as_str()
        ]
    );
    assert_eq!(results[1]["space"], "Home");
    assert_eq!(sim.requests("search").len(), 2);
}

fn named_spaces() -> Value {
    json!({ "user-1": { "space": {
        "s1": { "value": { "value": { "id": "s1", "name": "Arena" } } },
        "s2": { "value": { "value": { "id": "s2", "name": "Omni Knight\u{2019}s Space" } } },
        "s3": { "value": { "value": { "id": "s3", "name": "Omni Labs" } } },
    } } })
}

#[test]
fn a_search_is_limited_to_the_space_the_request_names() {
    let sim = Sim::default();
    *sim.spaces.borrow_mut() = named_spaces();
    for (id, page) in [("s1", uid(1)), ("s2", uid(2)), ("s3", uid(3))] {
        sim.searches
            .borrow_mut()
            .insert(id.into(), Ok(found(&[page], "Page")));
    }
    // The name as the request writes it, with a plain apostrophe and other case, is the space written with a curly one.
    for asked in ["Omni Knight's Space", "omni knight\u{2019}s  space", "s2"] {
        sim.log.borrow_mut().clear();
        let out = run(
            &sim,
            "notion_search",
            json!({ "query": "x", "space": asked }),
        )
        .unwrap();
        let results = out["results"].as_array().unwrap();
        assert_eq!(results.len(), 1, "{asked}");
        assert_eq!(results[0]["space"], "Omni Knight\u{2019}s Space");
        let searches = sim.requests("search");
        assert_eq!(searches.len(), 1, "only the named space is asked: {asked}");
        assert_eq!(searches[0]["spaceId"], "s2");
        // The answer still says what spaces there are.
        assert_eq!(out["spaces"].as_array().unwrap().len(), 3);
    }
    // A name that is part of exactly one space's name is that space.
    let out = run(&sim, "notion_search", json!({ "space": "arena" })).unwrap();
    assert_eq!(out["results"][0]["space"], "Arena");
    // A name that fits two spaces, or none, is an error that says what the spaces are, and asks nothing of them.
    sim.log.borrow_mut().clear();
    let error = run(&sim, "notion_search", json!({ "space": "Omni" })).unwrap_err();
    assert!(
        error.contains("fits more than one space") && error.contains("Omni Labs"),
        "{error}"
    );
    let error = run(&sim, "notion_search", json!({ "space": "Nowhere" })).unwrap_err();
    assert!(
        error.contains("No Notion space of this account is named \"Nowhere\"")
            && error.contains("Arena"),
        "{error}"
    );
    assert!(sim.requests("search").is_empty());
    assert!(run(&sim, "notion_search", json!({ "space": 5 })).is_err());
}

/// A search asks for a hundred results of a space, where the web app's quick find asks for twenty (which a live workspace answered),
/// and asks again for twenty when Notion refuses the larger number: a list that was cut at twenty hid what a run was looking for.
#[test]
fn a_search_asks_for_a_hundred_and_for_twenty_when_that_is_refused() {
    let sim = Sim::default();
    *sim.spaces.borrow_mut() = spaces();
    let many: Vec<String> = (100..160).map(uid).collect();
    sim.searches
        .borrow_mut()
        .insert("space-a".into(), Ok(found(&many, "Page")));
    sim.searches
        .borrow_mut()
        .insert("space-b".into(), Ok(found(&[], "")));
    assert_eq!(
        run(&sim, "notion_search", json!({ "query": "p" })).unwrap()["results"]
            .as_array()
            .unwrap()
            .len(),
        60
    );
    assert!(
        sim.requests("search")
            .iter()
            .all(|body| body["limit"] == 100)
    );

    sim.log.borrow_mut().clear();
    sim.max_limit.set(20);
    let out = run(&sim, "notion_search", json!({ "query": "p" })).unwrap();
    assert_eq!(out["results"].as_array().unwrap().len(), 60);
    let limits: Vec<u64> = sim
        .requests("search")
        .iter()
        .map(|body| body["limit"].as_u64().unwrap())
        .collect();
    assert_eq!(limits, [100, 20, 100, 20], "each space: a hundred, refused, twenty");
}

#[test]
fn six_spaces_are_searched_and_a_strange_answer_is_explained() {
    let sim = Sim::default();
    let table: serde_json::Map<String, Value> = (1..=8)
        .map(|n| {
            (
                format!("s{n}"),
                json!({ "value": { "id": format!("s{n}"), "name": format!("Space {n}") } }),
            )
        })
        .collect();
    *sim.spaces.borrow_mut() = json!({ "user-1": { "space": table } });
    for n in 1..=8 {
        sim.searches
            .borrow_mut()
            .insert(format!("s{n}"), Ok(found(&[uid(n)], "Page")));
    }
    let out = run(&sim, "notion_search", json!({ "query": "p" })).unwrap();
    assert_eq!(out["results"].as_array().unwrap().len(), 6);
    assert_eq!(out["spaces"].as_array().unwrap().len(), 8);

    *sim.spaces.borrow_mut() = json!({ "errorId": "1", "message": "m" });
    let error = run(&sim, "notion_search", json!({})).unwrap_err();
    assert_eq!(
        error,
        "getSpaces answered without any space (keys: errorId, message)"
    );
    *sim.spaces.borrow_mut() = spaces();
    sim.searches
        .borrow_mut()
        .insert("space-a".into(), Ok(json!({ "weird": true })));
    sim.searches
        .borrow_mut()
        .insert("space-b".into(), Ok(json!({ "weird": true })));
    let error = run(&sim, "notion_search", json!({})).unwrap_err();
    assert_eq!(error, "search answered without results (keys: weird)");
}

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
