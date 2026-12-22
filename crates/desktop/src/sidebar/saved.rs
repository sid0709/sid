//! The agent's chats kept on disk, one file each in the profile's `agent-chats` folder, so that
//! the list in the panel's clock menu is still there after Sid is closed and a chat can be
//! taken up again with what the agent knew of it.
//!
//! A file holds what the panel shows (the person's words, the agent's replies, the lines of what
//! it did, the pages it drew on) and the thread the next run is told of
//! (`sid_harness::thread`). Cards that wait for the person (a question, an offer to keep an
//! answer) and pictures are not kept: a chat taken up later has no card left to answer, and
//! nothing of the vault goes to the disk here.

use std::{
    fs,
    io::{self, Write},
    path::Path,
    time::{SystemTime, UNIX_EPOCH},
};

use serde::{Deserialize, Deserializer, Serialize, de::DeserializeOwned};
use sid_harness::{
    mission::board::Stage,
    thread::{Item, Line},
};

use super::{Entry, entry::Work};

/// How many chats are kept; the least recently changed go first.
const KEPT: usize = 50;
const VERSION: u32 = 1;
const EXTENSION: &str = "json";

/// What of an entry of the panel a file keeps.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(tag = "t", rename_all = "snake_case")]
pub(super) enum Kept {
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
        how: super::timer::How,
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
    pub(super) fn kept(&self) -> Option<Kept> {
        Some(match self {
            Self::User(text) => Kept::User { text: text.clone() },
            Self::Activity(text) => Kept::Activity {
                text: text.clone(),
                kind: None,
            },
            Self::Worked { text, kind } => Kept::Activity {
                text: text.clone(),
                kind: Some(kind.clone()),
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
            Self::Draft(draft) => Kept::Activity {
                text: draft.kept_text(),
                kind: None,
            },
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
    pub(super) fn entry(self) -> Entry {
        match self {
            Self::User { text } => Entry::User(text),
            Self::Activity { text, kind: None } => Entry::Activity(text),
            Self::Activity {
                text,
                kind: Some(kind),
            } => Entry::Worked { text, kind },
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

/// One line of a chat's thread, as `sid_harness::thread::Line` but able to be written.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub(super) struct KeptLine {
    v: u32,
    ts: String,
    run: String,
    item: Item,
}

impl From<&Line> for KeptLine {
    fn from(line: &Line) -> Self {
        Self {
            v: line.v,
            ts: line.ts.clone(),
            run: line.run.clone(),
            item: line.item.clone(),
        }
    }
}

impl From<KeptLine> for Line {
    fn from(line: KeptLine) -> Self {
        Self {
            v: line.v,
            ts: line.ts,
            run: line.run,
            item: line.item,
        }
    }
}

/// A chat as its file holds it.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub(super) struct SavedChat {
    version: u32,
    pub(super) id: String,
    /// When the chat began and when it last changed, in seconds since 1970.
    pub(super) started: u64,
    pub(super) updated: u64,
    pub(super) entries: Vec<Kept>,
    #[serde(default)]
    pub(super) lines: Vec<KeptLine>,
}

impl SavedChat {
    pub(super) fn new(
        id: String,
        started: u64,
        entries: Vec<Kept>,
        lines: impl IntoIterator<Item = KeptLine>,
    ) -> Self {
        Self {
            version: VERSION,
            id,
            started,
            updated: now(),
            entries,
            lines: lines.into_iter().collect(),
        }
    }

    /// What the chat is called in the list: what the person first asked, in its first line.
    pub(super) fn title(&self) -> Option<String> {
        self.first_input().map(super::first_line)
    }

    /// What the person first asked, whole.
    pub(super) fn first_input(&self) -> Option<&str> {
        self.entries.iter().find_map(|entry| match entry {
            Kept::User { text } => Some(text.as_str()),
            _ => None,
        })
    }
}

/// A chat in the list of the clock menu.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) struct Summary {
    pub(super) id: String,
    pub(super) title: String,
    /// What the person first asked in the chat, whole, which a copy button of the list takes.
    pub(super) first: String,
    updated: u64,
}

pub(super) fn now() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |since| since.as_secs())
}

/// A name no other chat has: the time it began, and two bytes of chance for two that began in
/// the same second.
pub(super) fn new_id() -> String {
    let mut bytes = [0u8; 2];
    let _ = getrandom::fill(&mut bytes);
    format!("{}-{:02x}{:02x}", now(), bytes[0], bytes[1])
}

/// Whether a name is one `new_id` could have made, so that it never leads out of the folder.
fn valid(id: &str) -> bool {
    !id.is_empty()
        && id.len() <= 40
        && id
            .bytes()
            .all(|byte| byte.is_ascii_alphanumeric() || byte == b'-')
}

/// Writes the chat whole, or not at all: the file is made beside it and moved in.
pub(super) fn save(folder: &Path, chat: &SavedChat) -> io::Result<()> {
    if !valid(&chat.id) {
        return Err(io::Error::new(io::ErrorKind::InvalidInput, "bad chat name"));
    }
    fs::create_dir_all(folder)?;
    let mut file = tempfile::NamedTempFile::new_in(folder)?;
    serde_json::to_writer(file.as_file_mut(), chat)?;
    file.as_file_mut().flush()?;
    file.persist(folder.join(format!("{}.{EXTENSION}", chat.id)))
        .map_err(|error| error.error)?;
    trim(folder);
    Ok(())
}

pub(super) fn load(folder: &Path, id: &str) -> Option<SavedChat> {
    if !valid(id) {
        return None;
    }
    let bytes = fs::read(folder.join(format!("{id}.{EXTENSION}"))).ok()?;
    let chat: SavedChat = serde_json::from_slice(&bytes).ok()?;
    (chat.version <= VERSION && chat.id == id).then_some(chat)
}

/// The chats of the folder, the one changed last first. A file that cannot be read is left
/// alone and not listed.
pub(super) fn list(folder: &Path) -> Vec<Summary> {
    let mut chats: Vec<Summary> = chat_files(folder)
        .filter_map(|id| {
            let chat = load(folder, &id)?;
            Some(Summary {
                title: chat.title()?,
                first: chat.first_input()?.to_owned(),
                id,
                updated: chat.updated,
            })
        })
        .collect();
    chats.sort_by(|a, b| b.updated.cmp(&a.updated).then_with(|| b.id.cmp(&a.id)));
    chats
}

fn chat_files(folder: &Path) -> impl Iterator<Item = String> {
    fs::read_dir(folder)
        .into_iter()
        .flatten()
        .filter_map(Result::ok)
        .filter_map(|entry| {
            let path = entry.path();
            if path.extension()? != EXTENSION {
                return None;
            }
            let id = path.file_stem()?.to_str()?.to_owned();
            valid(&id).then_some(id)
        })
}

/// Lets go of the least recently changed chats beyond `KEPT`.
fn trim(folder: &Path) {
    let mut aged: Vec<(SystemTime, String)> = chat_files(folder)
        .filter_map(|id| {
            let changed = fs::metadata(folder.join(format!("{id}.{EXTENSION}")))
                .ok()?
                .modified()
                .ok()?;
            Some((changed, id))
        })
        .collect();
    if aged.len() <= KEPT {
        return;
    }
    aged.sort();
    let extra = aged.len() - KEPT;
    for (_, id) in aged.into_iter().take(extra) {
        let _ = fs::remove_file(folder.join(format!("{id}.{EXTENSION}")));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn chat(id: &str, updated: u64, first: &str) -> SavedChat {
        SavedChat {
            version: VERSION,
            id: id.into(),
            started: updated,
            updated,
            entries: vec![
                Kept::User { text: first.into() },
                Kept::Note {
                    text: "Opened the page".into(),
                    detail: "https://example.org/".into(),
                },
                Kept::Reply {
                    text: "Done.".into(),
                },
                Kept::Sources {
                    pages: vec![("Example".into(), "https://example.org/".into())],
                },
            ],
            lines: vec![KeptLine {
                v: 1,
                ts: "2026-12-07T10:00:00Z".into(),
                run: "20261207-100000-abcd".into(),
                item: Item::User {
                    via: Default::default(),
                    text: first.into(),
                    files: Vec::new(),
                },
            }],
        }
    }

    #[test]
    fn a_chat_comes_back_as_it_was_kept() {
        let folder = tempfile::tempdir().unwrap();
        let kept = chat("1-aa", 10, "Find a flight\nto Seoul");
        save(folder.path(), &kept).unwrap();
        assert_eq!(load(folder.path(), "1-aa"), Some(kept.clone()));
        // The thread's lines survive the trip, and become lines again.
        let line: Line = kept.lines[0].clone().into();
        assert_eq!(KeptLine::from(&line), kept.lines[0]);
    }

    #[test]
    fn the_list_has_the_latest_chat_first_and_names_it_by_its_first_ask() {
        let folder = tempfile::tempdir().unwrap();
        save(folder.path(), &chat("1-aa", 10, "Old task")).unwrap();
        save(folder.path(), &chat("2-bb", 30, "New task\nwith more")).unwrap();
        save(folder.path(), &chat("3-cc", 20, "Middle task")).unwrap();
        let titles: Vec<_> = list(folder.path())
            .into_iter()
            .map(|summary| summary.title)
            .collect();
        assert_eq!(titles, ["New task…", "Middle task", "Old task"]);
    }

    #[test]
    fn a_file_that_cannot_be_read_is_left_out_and_left_alone() {
        let folder = tempfile::tempdir().unwrap();
        save(folder.path(), &chat("1-aa", 10, "Task")).unwrap();
        fs::write(folder.path().join("2-bb.json"), "{ not json").unwrap();
        fs::write(folder.path().join("notes.txt"), "x").unwrap();
        assert_eq!(list(folder.path()).len(), 1);
        assert!(folder.path().join("2-bb.json").exists());
    }

    #[test]
    fn a_name_cannot_lead_out_of_the_folder() {
        let folder = tempfile::tempdir().unwrap();
        assert!(load(folder.path(), "../secret").is_none());
        assert!(save(folder.path(), &chat("../x", 1, "Task")).is_err());
        assert!(valid(&new_id()));
    }

    #[test]
    fn only_the_latest_chats_are_kept() {
        let folder = tempfile::tempdir().unwrap();
        for index in 0..KEPT + 5 {
            save(
                folder.path(),
                &chat(&format!("{index}-aa"), index as u64, "Task"),
            )
            .unwrap();
        }
        assert_eq!(chat_files(folder.path()).count(), KEPT);
    }

    #[test]
    fn what_waits_for_the_person_is_not_kept() {
        assert_eq!(
            Entry::NeedsKey { task: "x".into() }.kept(),
            None,
            "a task that waits for a key is asked again"
        );
        assert_eq!(
            Entry::Reply("Hi".into())
                .kept()
                .map(Kept::entry)
                .map(|entry| matches!(entry, Entry::Reply(text) if text == "Hi")),
            Some(true)
        );
    }

    #[test]
    fn how_long_a_task_took_is_kept_with_the_chat() {
        let took = Entry::Took {
            millis: 83_400,
            how: super::super::timer::How::Failed,
            cost: 0.0125,
            stages: Vec::new(),
        };
        let kept = took.kept().expect("the length of a task is kept");
        let json = serde_json::to_string(&kept).unwrap();
        assert_eq!(
            json,
            r#"{"t":"took","millis":83400,"how":"failed","cost":0.0125}"#
        );
        let back: Kept = serde_json::from_str(&json).unwrap();
        assert!(matches!(
            back.entry(),
            Entry::Took {
                millis: 83_400,
                how: super::super::timer::How::Failed,
                cost,
                ..
            } if cost == 0.0125
        ));
        // A line written with no word of how the task ended is one of a task that finished.
        let plain: Kept = serde_json::from_str(r#"{"t":"took","millis":900}"#).unwrap();
        assert!(matches!(
            plain.entry(),
            Entry::Took {
                millis: 900,
                how: super::super::timer::How::Done,
                cost,
                ..
            } if cost == 0.
        ));
    }

    #[test]
    fn the_list_keeps_what_was_first_asked_whole_for_its_copy_button() {
        let dir = tempfile::tempdir().unwrap();
        let first = "Find the cheapest flight to Busan\nand book the aisle seat";
        save(dir.path(), &chat("1-aa", 10, first)).unwrap();
        let chats = list(dir.path());
        assert_eq!(chats[0].title, "Find the cheapest flight to Busan…");
        assert_eq!(chats[0].first, first);
    }
}
