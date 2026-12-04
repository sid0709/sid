use std::collections::BTreeMap;

use serde_json::{Value, json};

pub enum PageInteraction {
    Fill {
        world: i64,
        origin: String,
        values: BTreeMap<String, String>,
    },
    Select {
        world: i64,
        origin: String,
        area: bool,
    },
}

impl PageInteraction {
    pub(super) fn protocol(self) -> (&'static str, Value) {
        let (world, script, input) = match self {
            Self::Fill {
                world,
                origin,
                values,
            } => (world, include_str!("fill.js"), json!([origin, values])),
            Self::Select {
                world,
                origin,
                area,
            } => (world, include_str!("select.js"), json!([origin, area])),
        };
        (
            "Runtime.evaluate",
            json!({
                "contextId": world,
                "expression": format!("({script})(...{input})"),
                "returnByValue": true,
                "awaitPromise": true,
                "silent": true,
            }),
        )
    }
}
