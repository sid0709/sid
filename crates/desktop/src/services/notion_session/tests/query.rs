use serde_json::{Value, json};

use super::{
    read::tasks,
    run,
    sim::{Sim, block, uid},
};

fn rows(filter: Value) -> Result<Vec<String>, String> {
    let (sim, database, _, _) = tasks();
    let out = run(
        &sim,
        "notion_query",
        json!({ "data_source_id": database, "filter": filter }),
    )?;
    Ok(out["rows"]
        .as_array()
        .unwrap()
        .iter()
        .map(|row| row["title"].as_str().unwrap().to_owned())
        .collect())
}

#[test]
fn a_filter_on_a_property_the_database_lacks_names_the_properties_it_has() {
    // A live run filtered a task list on "Name" when its title property was called "Task", was
    // answered with no rows, and read the whole list to find out why.
    let error = rows(json!({ "property": "Task", "equals": "Task one" })).unwrap_err();
    assert!(error.contains("no property \"Task\""), "{error}");
    assert!(
        error.contains("Name") && error.contains("Status"),
        "{error}"
    );
    assert!(error.contains("Name one of them in the filter"), "{error}");
    // A property it has is found whatever its case, in either form of the filter, and a filter
    // that names none is applied to every field as it was.
    assert_eq!(
        rows(json!({ "property": "name", "equals": "task one" })).unwrap(),
        ["Task one"]
    );
    assert_eq!(
        rows(json!({ "property": "STATUS", "select": { "equals": "open" } })).unwrap(),
        ["Task two"]
    );
    assert_eq!(rows(json!({ "contains": "open" })).unwrap(), ["Task two"]);
}

#[test]
fn what_says_the_list_is_partial_comes_before_its_rows() {
    // A result is cut at its end when it is long, and the rows are most of it: a live run was shown 17 of 25 rows, never saw the note
    // that closed the list ("Only the first 25 rows were read"), and looked for the row it needed among the 17.
    let (sim, database, _, _) = tasks();
    sim.query.borrow_mut().as_mut().unwrap()["result"]["reducerResults"]["collection_group_results"]
        ["total"] = json!(33);
    let out = run(&sim, "notion_query", json!({ "data_source_id": database })).unwrap();
    let text = serde_json::to_string_pretty(&out).unwrap();
    let at = |key: &str| {
        text.find(&format!("\"{key}\""))
            .unwrap_or_else(|| panic!("{key} is missing: {text}"))
    };
    assert!(at("total") < at("rows") && at("note") < at("rows"), "{text}");
    assert_eq!(out["total"], 33);
    assert!(
        out["note"]
            .as_str()
            .unwrap()
            .contains("Only the first 2 rows were read"),
        "{text}"
    );
    // A list that was read whole has no note, and the rows are as they were.
    let (sim, database, _, _) = tasks();
    let out = run(&sim, "notion_query", json!({ "data_source_id": database })).unwrap();
    assert!(out.get("note").is_none() && out["rows"].as_array().unwrap().len() == 2);
}

/// A database with `n` rows, the canned answer of `queryCollection` holding all their IDs.
fn database_of(n: u32) -> (Sim, String) {
    let (sim, database, collection, _) = tasks();
    let mut ids = Vec::new();
    let mut known = serde_json::Map::new();
    for number in 0..n {
        let id = uid(1000 + number);
        let mut row = block(&id, "page", &collection, json!([[format!("Task {number:03}")]]), &[]);
        row["parent_table"] = json!("collection");
        row["properties"]["st"] = json!([["Open"]]);
        known.insert(id.clone(), json!({ "value": { "value": row.clone(), "role": "editor" } }));
        sim.add(&id, row);
        ids.push(id);
    }
    {
        let mut query = sim.query.borrow_mut();
        let answer = query.as_mut().unwrap();
        answer["result"]["reducerResults"]["collection_group_results"]["blockIds"] = json!(ids);
        for (id, record) in known {
            answer["recordMap"]["block"][id] = record;
        }
    }
    sim.slice_rows.set(true);
    (sim, database)
}

fn limits(sim: &Sim) -> Vec<u64> {
    sim.requests("queryCollection")
        .iter()
        .map(|body| {
            body["loader"]["reducers"]["collection_group_results"]["limit"]
                .as_u64()
                .unwrap()
        })
        .collect()
}

/// A live run read a list of 33 tasks and was given 25 of them (17 of those, for the length of the answer), and had to filter for the
/// one it needed. Rows are asked for in larger numbers while the database has more than the answer held.
#[test]
fn every_row_of_a_database_is_read() {
    let (sim, database) = database_of(33);
    let out = run(&sim, "notion_query", json!({ "data_source_id": database })).unwrap();
    assert_eq!(out["rows"].as_array().unwrap().len(), 33);
    assert!(out.get("note").is_none(), "{out}");
    assert_eq!(out["total"], 33);
    assert_eq!(limits(&sim), [100], "a list of 33 is read by the first request");

    let (sim, database) = database_of(250);
    let out = run(&sim, "notion_query", json!({ "data_source_id": database })).unwrap();
    assert_eq!(out["rows"].as_array().unwrap().len(), 250);
    assert!(out.get("note").is_none(), "{out}");
    assert_eq!(limits(&sim), [100, 1_000], "the second request is for more than the first held");
}

/// A larger request that Notion refuses leaves the rows already read, and says they are the first of the list.
#[test]
fn a_larger_request_that_is_refused_leaves_the_rows_already_read_and_says_so() {
    let (sim, database) = database_of(250);
    sim.max_limit.set(100);
    let out = run(&sim, "notion_query", json!({ "data_source_id": database })).unwrap();
    assert_eq!(out["rows"].as_array().unwrap().len(), 100);
    assert_eq!(out["total"], 250);
    assert!(out["note"].as_str().unwrap().contains("Only the first 100 rows were read"), "{out}");
    assert_eq!(limits(&sim), [100, 1_000], "a refusal ends the asking for more");
    // The first request is the one that must be answered: refused, it is the tool's failure.
    let (sim, database) = database_of(5);
    sim.max_limit.set(50);
    let error = run(&sim, "notion_query", json!({ "data_source_id": database })).unwrap_err();
    assert!(error.contains("HTTP 400"), "{error}");
}
