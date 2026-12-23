//! The files of Full Agent's chats: those that go with the person's next message, which stand in the composer until the
//! window says how it went, and what a press on a file's card asks of the window.

use std::path::PathBuf;

use gpui::Context;
use sid_harness::{mission::MadeFile, work::Unfit};

use super::{AgentHome, LiveRequest};
use crate::files::{Press, Told, Tray};

/// How long a card says what came of a press on it.
const TOLD_MS: f64 = 1800.0;

/// What came of the last press on a file's card, and until when it is said.
pub(super) struct Said {
    of: PathBuf,
    told: Told,
    pub(super) until: f64,
}

impl AgentHome {
    /// Which files are on the clipboard, as the system's file manager puts them there: a paste takes them in.
    pub fn pastes_files(&mut self, copied: fn() -> Vec<PathBuf>, cx: &mut Context<Self>) {
        self.files.update(cx, |files, _| files.copied_by(copied));
    }

    /// The composer's files, for a test to choose without the system's window.
    #[doc(hidden)]
    pub fn composer_files(&self) -> &gpui::Entity<Tray> {
        &self.files
    }

    /// The files that went with the last request are in their mission's chat.
    pub fn files_went(&mut self, cx: &mut Context<Self>) {
        self.files.update(cx, |files, cx| files.went(cx));
    }

    /// They did not go, and wait in the composer again. `why`: which of them could not be taken, by its place.
    pub fn files_came_back(&mut self, why: Option<(usize, Unfit)>, cx: &mut Context<Self>) {
        self.files.update(cx, |files, cx| files.came_back(why, cx));
    }

    /// The words they went with are in the composer again too, when nothing else is written there.
    pub fn words_came_back(&mut self, words: String, cx: &mut Context<Self>) {
        if self.prompt.read(cx).text().trim().is_empty() {
            self.prompt
                .update(cx, |prompt, cx| prompt.set_text(words, cx));
        }
    }

    /// What came of a press on the card of the file at `path`, which its card says for a moment.
    pub fn tell_of_file(&mut self, path: PathBuf, told: Told, cx: &mut Context<Self>) {
        self.said = Some(Said {
            of: path,
            told,
            until: self.now_ms() + TOLD_MS,
        });
        cx.notify();
    }

    pub(crate) fn told_of(&self, file: &MadeFile) -> Option<Told> {
        let said = self.said.as_ref().filter(|said| said.of == file.path)?;
        Some(said.told)
    }

    pub(crate) fn press_file(
        &mut self,
        mission: u64,
        file: MadeFile,
        press: Press,
        cx: &mut Context<Self>,
    ) {
        cx.emit(LiveRequest::File {
            mission,
            file,
            press,
        });
    }
}
