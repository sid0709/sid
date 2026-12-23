//! What the cards of files say in the panel, in the person's language. The words are those of Full Agent.

use agent_home::files::{Says, Told};
use sid_harness::work::Unfit;

use crate::locale::{message, phrase, t};

/// What a picture pasted into the field is called.
pub(in crate::sidebar) const PASTED: &str = "Pasted picture";

pub(in crate::sidebar) fn says(says: Says<'_>) -> String {
    let words = match says {
        Says::Kind(called) => return message(called.to_owned()),
        Says::Unfit(name, Unfit::Gone) => return phrase("“{}” is no longer there.", &[&name]),
        Says::Unfit(name, Unfit::Folder) => {
            return phrase("“{}” is a folder. Add the files in it.", &[&name]);
        }
        Says::Unfit(name, Unfit::Unreadable) => return phrase("“{}” cannot be read.", &[&name]),
        Says::Unfit(name, Unfit::Unkept) => {
            return phrase(
                "“{}” could not be copied for Sid. Is the disk full?",
                &[&name],
            );
        }
        Says::Reveal if cfg!(target_os = "macos") => t("Show in Finder"),
        Says::Reveal => t("Show in Folder"),
        Says::Save => t("Save to Downloads"),
        Says::Told(Told::Saved) => t("Saved to Downloads"),
        Says::Told(Told::Gone) => t("This file is no longer there"),
        Says::Told(Told::NotSaved) => t("It could not be saved"),
        Says::Told(Told::NotOpened) => t("It could not be opened"),
        Says::Attach => t("Add files"),
        Says::TakeBack => t("Take it back"),
    };
    words.to_owned()
}
