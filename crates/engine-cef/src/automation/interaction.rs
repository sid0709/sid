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
    /// Fills a new password into the focused password field and its repeat; answers how many
    /// fields took it and the user name the form holds.
    NewPassword {
        world: i64,
        origin: String,
        password: String,
    },
    /// Plays, pauses, mutes, loops, shows the controls of, or floats the video or audio at a
    /// point of the page, as the person asked from the page menu.
    Media {
        world: i64,
        origin: String,
        x: i32,
        y: i32,
        action: &'static str,
    },
    /// The page's title, address and visible text, for the agent to read as reference.
    PageText {
        world: i64,
    },
    /// What another program asked of the page: a map of its controls, a search, a read, an
    /// element's box, a focus, a choice in a list, a scroll (`control.js`).
    Control {
        world: i64,
        request: Value,
    },
    /// The box of the picture at a point of the page, in page coordinates, and its alt text.
    ElementBox {
        world: i64,
        origin: String,
        x: i32,
        y: i32,
    },
    /// Hides the element at a point of the page and answers a selector that finds it again,
    /// or `null`.
    PickElement {
        world: i64,
        origin: String,
        x: i32,
        y: i32,
    },
}

impl PageInteraction {
    pub(super) fn protocol(self) -> (&'static str, Value) {
        // Only what the person chose from the page menu runs as their gesture: playing media
        // and picture-in-picture need one.
        let gesture = matches!(self, Self::Media { .. });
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
            Self::NewPassword {
                world,
                origin,
                password,
            } => (
                world,
                include_str!("new_password.js"),
                json!([origin, password]),
            ),
            Self::Media {
                world,
                origin,
                x,
                y,
                action,
            } => (
                world,
                include_str!("media.js"),
                json!([origin, x, y, action]),
            ),
            Self::PageText { world } => (world, include_str!("page_text.js"), json!([])),
            Self::Control { world, request } => {
                (world, include_str!("control.js"), json!([request]))
            }
            Self::ElementBox {
                world,
                origin,
                x,
                y,
            } => (world, include_str!("element_box.js"), json!([origin, x, y])),
            Self::PickElement {
                world,
                origin,
                x,
                y,
            } => (
                world,
                include_str!("pick_element.js"),
                json!([origin, x, y]),
            ),
        };
        (
            "Runtime.evaluate",
            json!({
                "contextId": world,
                "expression": format!("({script})(...{input})"),
                "returnByValue": true,
                "awaitPromise": true,
                "silent": true,
                "userGesture": gesture,
            }),
        )
    }
}
