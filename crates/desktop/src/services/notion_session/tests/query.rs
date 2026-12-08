use serde_json::{Value, json};

use super::{read::tasks, run};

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
