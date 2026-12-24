//! The agent's chats kept on disk, one file each in the profile's `agent-chats` folder, so that
//! the list in the panel's clock menu is still there after Sid is closed and a chat can be
//! taken up again with what the agent knew of it.
//!
//! A file holds what the panel shows (the person's words, the agent's replies, the lines of what
//! it did, the pages it drew on) and the thread the next run is told of
//! (`sid_harness::thread`). Cards that wait for the person (a question, an offer to keep an
//! answer) and pictures are not kept: a chat taken up later has no card left to answer, and
//! nothing of the vault goes to the disk here.
//!
//! The files of a chat stand beside its own, in a folder of its name, and go with it.

mod kept;
#[cfg(test)]
mod tests;

pub(super) use kept::{Kept, names};

use std::{
    fs,
    io::{self, Write},
    path::{Path, PathBuf},
    time::{Duration, SystemTime, UNIX_EPOCH},
};

use serde::{Deserialize, Serialize};
use sid_harness::thread::{Item, Line, Thread};

/// How many chats are kept; the least recently changed go first.
const KEPT: usize = 50;
const VERSION: u32 = 1;
const EXTENSION: &str = "json";
/// How long files wait for the chat they were handed over in: large ones are copied before their message is said.
const UNSAID: Duration = Duration::from_secs(24 * 60 * 60);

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

    /// Whether its last task did not come to its end, so that there is something to go on with.
    pub(super) fn unfinished(&self) -> bool {
        let lines = self.lines.iter().cloned().map(Into::into).collect();
        Thread {
            lines,
            ..Thread::default()
        }
        .unfinished()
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
    /// Its last task did not come to its end.
    pub(super) unfinished: bool,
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

/// Where the file of a chat is.
fn file_of(folder: &Path, id: &str) -> PathBuf {
    folder.join(format!("{id}.{EXTENSION}"))
}

/// Where the files of a chat are. Nobody makes that folder before there is one.
pub(super) fn files_of(folder: &Path, id: &str) -> Option<PathBuf> {
    valid(id).then(|| folder.join(id))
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
    file.persist(file_of(folder, &chat.id))
        .map_err(|error| error.error)?;
    trim(folder);
    Ok(())
}

pub(super) fn load(folder: &Path, id: &str) -> Option<SavedChat> {
    if !valid(id) {
        return None;
    }
    let bytes = fs::read(file_of(folder, id)).ok()?;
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
                unfinished: chat.unfinished(),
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

/// Lets go of a chat, and of its files with it.
pub(super) fn delete(folder: &Path, id: &str) {
    if let Some(files) = files_of(folder, id) {
        let _ = fs::remove_file(file_of(folder, id));
        let _ = fs::remove_dir_all(files);
    }
}

/// When a chat last changed: its file, or the files of a run that goes on for long with nothing said.
fn changed(folder: &Path, id: &str) -> Option<SystemTime> {
    let at = |path| fs::metadata(path).ok()?.modified().ok();
    at(file_of(folder, id)).max(at(folder.join(id)))
}

/// Lets go of the least recently changed chats beyond `KEPT`, and of files that no chat was kept for.
fn trim(folder: &Path) {
    let mut aged: Vec<(SystemTime, String)> = chat_files(folder)
        .filter_map(|id| Some((changed(folder, &id)?, id)))
        .collect();
    aged.sort();
    let extra = aged.len().saturating_sub(KEPT);
    for (_, id) in aged.into_iter().take(extra) {
        delete(folder, &id);
    }
    for id in unsaid(folder) {
        delete(folder, &id);
    }
}

/// The chats that have files and nothing else since long ago: Sid went down between the two.
fn unsaid(folder: &Path) -> Vec<String> {
    let long_ago = SystemTime::now() - UNSAID;
    fs::read_dir(folder)
        .into_iter()
        .flatten()
        .filter_map(Result::ok)
        .filter(|entry| entry.file_type().is_ok_and(|kind| kind.is_dir()))
        .filter_map(|entry| entry.file_name().into_string().ok())
        // A name that begins with a time is one `new_id` made: nothing else of the folder is let go of.
        .filter(|id| valid(id) && began(id).is_some() && !file_of(folder, id).exists())
        .filter(|id| changed(folder, id).is_some_and(|at| at < long_ago))
        .collect()
}

/// When the chat of this name began, in seconds since 1970, as `new_id` wrote it.
fn began(id: &str) -> Option<u64> {
    id.split_once('-')?.0.parse().ok()
}
