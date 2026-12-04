use std::collections::BTreeMap;

use serde_json::{Value, json};

pub enum PageInteraction {
    Fill {
        world: i64,
        origin: String,
        values: BTreeMap<String, String>,
    },
    WatchLasso {
        world: i64,
        origin: String,
        hotkey: &'static str,
        text: bool,
    },
    StopLassoWatch {
        world: i64,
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
            Self::WatchLasso {
                world,
                origin,
                hotkey,
                text,
            } => (
                world,
                include_str!("lasso_watch.js"),
                json!([origin, hotkey, text]),
            ),
            Self::StopLassoWatch { world } => (
                world,
                "() => { globalThis.sidStopLassoWatch?.(); }",
                json!([]),
            ),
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
