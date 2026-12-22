//! Where the files of a chat are: those the person hands over and those its runs make. They stand in a folder of the
//! chat's own beside the file the chat is kept in (`saved.rs`), so they come back with it and go with it. A window whose
//! chats nobody keeps has them in a folder of its own, which goes when the window closes.

use super::{Sidebar, saved};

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

    /// The window closes: files that no chat on disk stands beside go with it.
    pub(crate) fn forget_files(&mut self) {
        self.passing = None;
    }
}

#[cfg(test)]
mod tests;
