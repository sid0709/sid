use serde_json::{Value, json};

pub enum TranslationRequest {
    World(String),
    Start(i64),
    Batch(i64),
    Apply(i64, Vec<(u32, String)>),
    Restore(i64),
}

impl TranslationRequest {
    pub(super) fn protocol(self) -> (&'static str, Value) {
        let (world, expression) = match self {
            Self::World(frame_id) => {
                return (
                    "Page.createIsolatedWorld",
                    json!({ "frameId": frame_id, "worldName": "Sid Page Translation" }),
                );
            }
            Self::Start(world) => (world, include_str!("translate.js").to_owned()),
            Self::Batch(world) => (world, "globalThis.sidTranslation.take()".to_owned()),
            Self::Apply(world, texts) => (
                world,
                format!("globalThis.sidTranslation.apply({})", json!(texts)),
            ),
            Self::Restore(world) => (world, "globalThis.sidTranslation?.restore()".to_owned()),
        };
        (
            "Runtime.evaluate",
            json!({ "contextId": world, "expression": expression, "returnByValue": true, "silent": true }),
        )
    }
}
