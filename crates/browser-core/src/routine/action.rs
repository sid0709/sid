//! What a step does, why replay pauses at one, and a step in words.

use super::*;

/// What a step does.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum Action {
    /// Opens a web page.
    Navigate {
        url: String,
    },
    Click {
        target: Target,
    },
    /// Types into a field. A secret field keeps no text: `secret` is set and the person types it.
    Type {
        target: Target,
        #[serde(default)]
        text: String,
        #[serde(default)]
        secret: bool,
    },
    /// Chooses an option of a list.
    Select {
        target: Target,
        value: String,
    },
    /// Scrolls to a height of the page, in CSS pixels from its top.
    Scroll {
        y: i64,
    },
    Wait {
        ms: u64,
    },
    /// Presses keys, such as `Enter`.
    Key {
        keys: String,
    },
}

/// One step of a routine.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Step {
    #[serde(flatten)]
    pub action: Action,
    /// The page it was recorded on.
    #[serde(default)]
    pub page: String,
}

/// Why replay stops at a step for the person.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Pause {
    /// A serious control: the person clicks it themselves.
    Serious(Sensitivity),
    /// A secret field: the person types into it themselves.
    Secret,
}

/// A step in words, for the window to say in its own language.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Line<'a> {
    Go(&'a str),
    Click(&'a str),
    Type(&'a str, &'a str),
    TypeSecret(&'a str),
    Choose(&'a str, &'a str),
    Scroll,
    Wait(u64),
    Key(&'a str),
}
