//! How `notion_search` asks, as far as a live workspace has taught: a word by relevance, an empty query by what was edited last,
//! and the same query by relevance when the first form is refused.

use serde_json::json;

use super::{
    run,
    sim::{Sim, uid},
};

fn one_space(sim: &Sim) {
    *sim.spaces.borrow_mut() = json!({ "user-1": { "space": {
        "space-a": { "value": { "value": { "id": "space-a", "name": "Team" } } },
    } } });
}

fn recent(sim: &Sim) {
    let page = uid(1);
    sim.searches.borrow_mut().insert(
        "space-a".into(),
        Ok(json!({
            "results": [{ "id": page, "isNavigable": true }],
            "recordMap": { "block": { page.clone(): { "value": { "value": {
                "id": page, "type": "page", "alive": true, "properties": { "title": [["Recent"]] },
            } } } } },
        })),
    );
}

#[test]
fn an_empty_query_is_asked_by_last_edited_with_a_direction_and_by_relevance_when_that_is_refused() {
    let sim = Sim::default();
    one_space(&sim);
    recent(&sim);
    let out = run(&sim, "notion_search", json!({})).unwrap();
    assert_eq!(out["results"][0]["title"], "Recent");
    let sorts: Vec<_> = sim
        .requests("search")
        .iter()
        .map(|body| body["sort"].clone())
        .collect();
    assert_eq!(
        sorts,
        [json!({ "field": "lastEdited", "direction": "desc" })]
    );

    // A live workspace refused the field with no direction: the same query is asked by relevance, and the page is found.
    sim.log.borrow_mut().clear();
    sim.refused_sorts.borrow_mut().push("lastEdited".into());
    let out = run(&sim, "notion_search", json!({ "query": "" })).unwrap();
    assert_eq!(out["results"][0]["title"], "Recent");
    let sorts: Vec<_> = sim
        .requests("search")
        .iter()
        .map(|body| body["sort"].clone())
        .collect();
    assert_eq!(
        sorts,
        [
            json!({ "field": "lastEdited", "direction": "desc" }),
            json!({ "field": "relevance" })
        ]
    );
    assert!(
        sim.requests("search")
            .iter()
            .all(|body| body["query"] == "")
    );
}

#[test]
fn an_empty_query_that_is_refused_every_way_says_to_search_a_word_and_a_word_is_never_sorted_by_date()
 {
    let sim = Sim::default();
    one_space(&sim);
    recent(&sim);
    sim.refused_sorts
        .borrow_mut()
        .extend(["lastEdited".to_string(), "relevance".to_string()]);
    let error = run(&sim, "notion_search", json!({})).unwrap_err();
    assert!(
        error.contains("HTTP 400 for search: ValidationError"),
        "{error}"
    );
    assert!(
        error.contains("search a word of the page's title instead"),
        "{error}"
    );

    // A word is asked by relevance only, never by date: for a hundred results, and again for twenty when that is refused; a refusal of
    // it says no such thing.
    sim.log.borrow_mut().clear();
    let error = run(&sim, "notion_search", json!({ "query": "plan" })).unwrap_err();
    assert!(!error.contains("search a word"), "{error}");
    let sorts: Vec<_> = sim
        .requests("search")
        .iter()
        .map(|body| body["sort"].clone())
        .collect();
    let relevance = json!({ "field": "relevance" });
    assert_eq!(sorts, [relevance.clone(), relevance]);
}
