//! Where the files of a chat are: those the person hands over and those its runs make. They stand in a folder of the
//! chat's own beside the file the chat is kept in (`saved.rs`), so they come back with it and go with it. A window whose
//! chats nobody keeps has them in a folder of its own, which goes when the window closes.

mod cards;
mod clipboard;
mod handing;
mod press;
mod says;

pub(super) use cards::{Said, given, made};
pub(crate) use clipboard::copied_files;
pub(super) use handing::{Back, Handing, Message, send};
pub(super) use says::{PASTED, says};

use std::path::{Component, Path};

use agent_home::files::Tray;
use gpui::{App, AppContext as _, Entity};
use sid_harness::mission::MadeFile;

use super::{Entry, Sidebar, saved};

/// The files that go with the next message, as the panel's box keeps them.
pub(super) fn tray(cx: &mut App) -> Entity<Tray> {
    cx.new(|_| {
        let mut tray = Tray::default();
        tray.copied_by(copied_files);
        tray
    })
}

impl Sidebar {
    /// Gives the chat on screen its folder, before the first file comes. Nothing is made on the disk for it.
    pub(super) fn keep_files(&mut self) {
        let home = match &self.chats {
            Some(chats) => chats.clone(),
            None => match self.passing_home() {
                Some(home) => home,
                None => return,
            },
        };
        let id = self.chat_id.get_or_insert_with(saved::new_id);
        if let Some(folder) = saved::files_of(&home, id) {
            self.chat.keep_files_in(folder);
        }
    }

    fn passing_home(&mut self) -> Option<std::path::PathBuf> {
        if self.passing.is_none() {
            self.passing = tempfile::Builder::new().prefix("sid-files-").tempdir().ok();
        }
        self.passing.as_ref().map(|home| home.path().to_owned())
    }

    /// A run made this file, or made it anew: then it stands where it stood in the chat, as it is now.
    pub(super) fn file_made(&mut self, file: &MadeFile) {
        let ended = |entry: &Entry| matches!(entry, Entry::Took { .. });
        let run = self.transcript.iter().rposition(ended);
        let of_run = self.transcript[run.map_or(0, |at| at + 1)..].iter_mut();
        let mut known = of_run.filter_map(|entry| match entry {
            Entry::File(known) if known.path == file.path => Some(known),
            _ => None,
        });
        match known.next() {
            Some(known) => known.clone_from(file),
            None => self.append(Entry::File(file.clone())),
        }
    }

    /// The files the run made and its answer names stand right under the answer, as in the harness's own lines.
    pub(super) fn files_under(&mut self, answer: &str) {
        let ended = |entry: &Entry| matches!(entry, Entry::Took { .. });
        let run = self.transcript.iter().rposition(ended);
        let of_run = self.transcript.split_off(run.map_or(0, |at| at + 1));
        let is_named =
            |entry: &Entry| matches!(entry, Entry::File(file) if file.is_named_in(answer));
        let (named, others): (Vec<_>, Vec<_>) = of_run.into_iter().partition(is_named);
        self.transcript.extend(others.into_iter().chain(named));
    }

    /// Finds the files of a chat that is read from the disk where its files are now: the folder of a profile can stand
    /// elsewhere than when the chat was kept. One that is gone has no place, and its card says so.
    pub(super) fn find_files(&mut self) {
        let folder = self.chat.workspace().map(|files| files.folder().to_owned());
        for entry in &mut self.transcript {
            let files = match entry {
                Entry::Given { files, .. } => files.as_mut_slice(),
                Entry::File(file) => std::slice::from_mut(file),
                _ => continue,
            };
            for file in files {
                let name = Path::new(&file.name);
                // It may stand in a folder of its own there, as what a part of a task made does. No name leads out.
                let mut steps = name.components();
                let within = steps.all(|step| matches!(step, Component::Normal(_)));
                let place = folder.as_ref().filter(|_| within);
                let place = place.map(|folder| folder.join(name));
                file.path = place.filter(|place| place.is_file()).unwrap_or_default();
            }
        }
    }

    /// The files over the panel's field, which the window draws again when they change.
    pub(crate) fn files(&self) -> &Entity<Tray> {
        &self.tray
    }

    /// Whether the entry at `at` is what the person said with files alone: their names, which stand on the cards before it.
    pub(super) fn said_by_files(&self, at: usize) -> bool {
        let before = at.checked_sub(1).map(|before| &self.transcript[before]);
        matches!(self.transcript[at], Entry::User(_))
            && matches!(before, Some(Entry::Given { alone: true, .. }))
    }

    /// The tab shows a file of the chat on screen, which stays beside it. The tabs the chat works in come last: its next run
    /// begins in one of those.
    pub(crate) fn shows_beside(&mut self, tab: browser_core::TabId) {
        if !self.belongs.contains(&tab) {
            self.belongs.insert(0, tab);
        }
    }

    /// The window closes: files that no chat on disk stands beside go with it.
    pub(crate) fn forget_files(&mut self) {
        self.passing = None;
    }
}

#[cfg(test)]
mod tests;
