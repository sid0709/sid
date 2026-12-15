//! A function of the harness's run in a page of a site that a run's skills reach, kept out of sight
//! (`sid_harness::browse::SitePage`): `(function)(argument)` in an isolated world of the page, so
//! that the page's own scripts neither see it nor change what it calls, its promise awaited and
//! what it returned given back by value.

use serde_json::{Value, json};

pub(super) fn protocol(world: i64, source: &str, argument: &Value) -> (&'static str, Value) {
    (
        "Runtime.evaluate",
        json!({
            "contextId": world,
            "expression": format!("({source})({argument})"),
            "awaitPromise": true,
            "returnByValue": true,
            "silent": true,
        }),
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_function_is_called_with_its_argument_in_its_world_and_awaited() {
        let (method, params) = protocol(7, "async (a) => a.x + 1", &json!({"x": 1}));
        assert_eq!(method, "Runtime.evaluate");
        assert_eq!(params["contextId"], 7);
        assert_eq!(params["expression"], "(async (a) => a.x + 1)({\"x\":1})");
        assert_eq!((params["awaitPromise"].clone(), params["returnByValue"].clone()), (json!(true), json!(true)));
    }
}
