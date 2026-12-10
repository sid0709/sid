use serde_json::json;
use sid_harness::{ports::ToolPort, resource::ResourceKind, tools::Tool};

use super::Tools;

/// A run with no connected profile has only the clock: a tool it was never given asks first, writes
/// nothing on its own, and is unavailable when called.
#[test]
fn a_tool_the_run_was_not_given_is_unavailable() {
    let (tools, catalog) = Tools::catalog(None).unwrap();
    assert!(catalog.is_empty());
    let missing = Tool {
        id: "missing".into(),
        title: "Missing".into(),
        description: String::new(),
        kind: ResourceKind::App,
        reaches: Vec::new(),
    };
    assert!(!tools.approved_read(&missing));
    assert!(!tools.writes(&missing));
    assert!(tools.call(&missing, json!({})).is_err());
}
