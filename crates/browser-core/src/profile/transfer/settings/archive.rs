//! The settings an archive of a profile carries and applies.

use super::*;

impl ProfileTransfer {
    /// This transfer with the settings of `profile` and the keys the person gave the browser's
    /// commands, which belong to the app and not to a profile.
    pub fn with_settings(
        mut self,
        profile: &Profile,
        key_shortcuts: std::collections::BTreeMap<String, String>,
    ) -> Self {
        self.settings = Some(ProfileSettings::capture(profile));
        self.key_shortcuts = key_shortcuts;
        self
    }

    pub fn has_settings(&self) -> bool {
        self.settings.is_some()
    }

    /// The person's own keys for the browser's commands, as the archive has them. They are not
    /// checked here: setting a command's keys checks them.
    pub fn key_shortcuts(&self) -> &std::collections::BTreeMap<String, String> {
        &self.key_shortcuts
    }

    /// How much of each kind of library data this transfer holds. A bookmark is a page, in a
    /// folder or not.
    pub fn counts(&self) -> TransferCounts {
        fn pages(bookmarks: &[crate::Bookmark]) -> usize {
            bookmarks
                .iter()
                .map(|bookmark| match bookmark {
                    crate::Bookmark::Page(_) => 1,
                    crate::Bookmark::Folder {
                        pages: links,
                        folders,
                        ..
                    } => links.len() + pages(folders),
                })
                .sum()
        }
        TransferCounts {
            bookmarks: pages(&self.bookmarks),
            history: self.history.len(),
            reading_list: self.reading_list.len(),
            shortcuts: self.shortcuts.len(),
        }
    }

    /// Brings this transfer into `profile`. The profile changes only when all of it can: an
    /// archive whose settings do not fit leaves the profile as it was.
    pub fn import(&self, profile: &mut Profile, mode: ImportMode) -> Result<(), String> {
        let mut next = match (&self.settings, mode) {
            (Some(settings), ImportMode::Merge) => settings.merged(profile)?,
            (Some(settings), ImportMode::Replace) => settings.replaced(profile)?,
            (None, _) => profile.clone(),
        };
        if mode == ImportMode::Replace {
            next.bookmarks.clear();
            next.history.clear();
            next.reading_list.clear();
            next.shortcuts.clear();
        }
        // Merged into what is left, the archive's library is checked the way a sync's is.
        self.apply(&mut next);
        *profile = next;
        Ok(())
    }
}
