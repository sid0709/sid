//! Highlights and notes on a page: `annotate.js`, run in Sid's isolated world with a command and
//! its argument. The page cannot see that world, so what the script keeps (the text it read,
//! the notes it shows, the highlights it painted) is out of its reach. See the script for the
//! commands.

use serde_json::{Value, json};

pub struct AnnotateRequest {
    /// The isolated world of the page (`PageRequest::World`).
    pub world: i64,
    pub command: &'static str,
    pub arg: Value,
}

impl AnnotateRequest {
    pub const SOURCE: &'static str = include_str!("annotate.js");

    pub fn new(world: i64, command: &'static str, arg: Value) -> Self {
        Self {
            world,
            command,
            arg,
        }
    }

    pub(super) fn protocol(self) -> (&'static str, Value) {
        let Self {
            world,
            command,
            arg,
        } = self;
        (
            "Runtime.evaluate",
            json!({
                "contextId": world,
                "expression": format!("({})({command:?}, {arg})", Self::SOURCE),
                "returnByValue": true,
                "silent": true,
            }),
        )
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_command_is_the_script_called_with_it_in_the_world_it_names() {
        let (method, params) = AnnotateRequest::new(
            7,
            "paint",
            json!({"version": 3, "items": [{"id": 1, "start": 0, "end": 4, "color": "pink", "note": "a \"note\"\u{2028}"}]}),
        )
        .protocol();
        assert_eq!(method, "Runtime.evaluate");
        assert_eq!(params["contextId"], json!(7));
        assert_eq!(params["returnByValue"], json!(true));
        let expression = params["expression"].as_str().unwrap();
        assert!(expression.starts_with("((command, arg) =>"));
        // The argument is the object as serde_json prints it, whose keys come sorted or in the order
        // they were written, depending on a feature another crate of the build may turn on.
        assert!(expression.contains(")(\"paint\", {\""));
        assert!(expression.contains(r#""items":[{"#));
        // The note stays one string of the argument, quotes and all.
        assert!(expression.contains(r#"a \"note\""#));
    }

    #[test]
    fn the_script_answers_every_command_the_window_asks() {
        for command in [
            "text", "version", "paint", "anchor", "jump", "edit", "poll", "clear",
        ] {
            assert!(
                AnnotateRequest::SOURCE.contains(&format!("case '{command}'")),
                "{command}"
            );
        }
        // Nothing the person sees is written in the script: the window sends it in, translated.
        assert!(!AnnotateRequest::SOURCE.contains("Add a note"));
    }
}
