//! What a chat's file keeps of the panel's record, entry by entry.

use serde::{Deserialize, Deserializer, Serialize, de::DeserializeOwned};
use sid_harness::mission::{Crew, board::Stage};

use super::super::{Entry, crew, entry::Work, timer};

/// What of an entry of the panel a file keeps.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(tag = "t", rename_all = "snake_case")]
pub(in crate::sidebar) enum Kept {
    User {
        text: String,
    },
    Activity {
        text: String,
        /// What the line was, when a run told it. A line of the window's own has none, and so has
        /// every line of a chat kept before lines had a kind.
        #[serde(
            default,
            deserialize_with = "or_none",
            skip_serializing_if = "Option::is_none"
        )]
        kind: Option<Work>,
        /// The pieces of a task worked on side by side, which `text` says in a line: all that an
        /// older build shows of them.
        #[serde(
            default,
            deserialize_with = "or_none",
            skip_serializing_if = "Option::is_none"
        )]
        crew: Option<Crew>,
    },
    Note {
        text: String,
        #[serde(default)]
        detail: String,
    },
    Reply {
        text: String,
    },
    Sources {
        pages: Vec<(String, String)>,
    },
    /// How long a task took, in milliseconds, and how it ended.
    Took {
        millis: u64,
        #[serde(default)]
        how: timer::How,
        /// In dollars; nought in a file kept before costs were.
        #[serde(default)]
        cost: f64,
        /// The stages of the plan, for a task that had one.
        #[serde(
            default,
            deserialize_with = "or_none",
            skip_serializing_if = "Vec::is_empty"
        )]
        stages: Vec<Stage>,
    },
}

/// Reads what only the look of a chat stands on. What this build cannot read of it is left out: a
/// chat another build wrote opens all the same.
fn or_none<'de, D, T>(from: D) -> Result<T, D::Error>
where
    D: Deserializer<'de>,
    T: DeserializeOwned + Default,
{
    let value = serde_json::Value::deserialize(from)?;
    Ok(serde_json::from_value(value).unwrap_or_default())
}

impl Entry {
    /// What a file keeps of the entry, when it keeps anything.
    pub(in crate::sidebar) fn kept(&self) -> Option<Kept> {
        Some(match self {
            Self::User(text) => Kept::User { text: text.clone() },
            Self::Activity(text) => Kept::line(text.clone()),
            Self::Worked { text, kind } => Kept::Activity {
                text: text.clone(),
                kind: Some(kind.clone()),
                crew: None,
            },
            Self::Crew { crew, .. } => Kept::Activity {
                text: crew::line(crew),
                kind: None,
                crew: Some(crew.clone()),
            },
            Self::Note { text, detail } => Kept::Note {
                text: text.clone(),
                detail: detail.clone(),
            },
            Self::Reply(text) => Kept::Reply { text: text.clone() },
            Self::Sources(pages) => Kept::Sources {
                pages: pages.clone(),
            },
            Self::Took {
                millis,
                how,
                cost,
                stages,
            } => Kept::Took {
                millis: *millis,
                how: *how,
                cost: *cost,
                stages: stages.clone(),
            },
            Self::Draft(draft) => Kept::line(draft.kept_text()),
            Self::Picture(_)
            | Self::NeedsKey { .. }
            | Self::Ask(_)
            | Self::Offer(_)
            | Self::Fact(_)
            | Self::Remembered(_) => return None,
        })
    }
}

impl Kept {
    fn line(text: String) -> Self {
        Self::Activity {
            text,
            kind: None,
            crew: None,
        }
    }

    pub(in crate::sidebar) fn entry(self) -> Entry {
        match self {
            Self::User { text } => Entry::User(text),
            Self::Activity {
                crew: Some(mut crew),
                ..
            } => {
                // The run of a chat that is read from its file is over, however it ended.
                crew.end();
                Entry::Crew { crew, open: false }
            }
            Self::Activity {
                text,
                kind: Some(kind),
                ..
            } => Entry::Worked { text, kind },
            Self::Activity { text, .. } => Entry::Activity(text),
            Self::Note { text, detail } => Entry::Note { text, detail },
            Self::Reply { text } => Entry::Reply(text),
            Self::Sources { pages } => Entry::Sources(pages),
            Self::Took {
                millis,
                how,
                cost,
                stages,
            } => Entry::Took {
                millis,
                how,
                cost,
                stages,
            },
        }
    }
}
