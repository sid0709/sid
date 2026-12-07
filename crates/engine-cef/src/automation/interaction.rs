use std::collections::BTreeMap;

use serde_json::{Value, json};

pub enum PageInteraction {
    Fill {
        world: i64,
        origin: String,
        values: BTreeMap<String, String>,
    },
    /// Probe the focused email field, or fill the same field when alias creation completes.
    EmailAlias {
        world: i64,
        origin: String,
        address: Option<String>,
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
    /// A script of Sid's own (`RECORD`, `REPLAY`), run in Sid's isolated world with its input. The
    /// page cannot see the world, so what the script keeps and answers is out of its reach.
    Script {
        world: i64,
        source: &'static str,
        input: Value,
    },
}

impl PageInteraction {
    /// Records what the person does on a page, as steps (`record.js`).
    pub const RECORD: &'static str = include_str!("record.js");
    /// Finds a recorded step's control again, shows it, and waits for the person where a step is
    /// theirs to do (`replay.js`).
    pub const REPLAY: &'static str = include_str!("replay.js");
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
            Self::EmailAlias {
                world,
                origin,
                address,
            } => (
                world,
                include_str!("email_alias.js"),
                json!([origin, address]),
            ),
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
            Self::Script {
                world,
                source,
                input,
            } => (world, source, input),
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
