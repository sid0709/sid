//! The forms of the memories on Settings > Memory Vault (docs/diary-memory-keys.md §5.4): a memory added, edited,
//! pinned, unpinned or deleted by the person, and the writer turned on or off. The Memory Vault's file is changed
//! before the page comes back, so the page drawn next shows it.

use sid_harness::{
    diary,
    memories::{self, By, Kind, Refusal, Source},
};

use super::{Form, State};
use crate::locale::t;

impl State {
    /// Carries out a form of the memories; false when it asks for something the Memory Vault does not hold.
    pub(super) fn change_memories(&mut self, action: &str, form: &Form<'_>) -> bool {
        let field = |name: &str| form.get(name).map_or("", |value| value.as_ref());
        let Some(folder) = self.snapshot.folder.clone().filter(|_| !self.snapshot.guest) else {
            return false;
        };
        let now = diary::millis(crate::window::local_now());
        let kind = Kind::parse(field("kind"));
        let changed = memories::change(&folder, |kept| match action {
            "memory-add" => match kind {
                Some(kind) => {
                    let source = Source { by: By::Person, ..Source::default() };
                    kept.add(kind, field("text"), "", source, now).map(|_| ())
                }
                None => Err(Refusal::Empty),
            },
            "memory-edit" => kept.update(field("id"), kind, field("text"), By::Person, "", now),
            "memory-pin" => kept.pin(field("value"), true),
            "memory-unpin" => kept.pin(field("value"), false),
            "memory-delete" => kept.remove(field("value"), By::Person).map(|_| ()),
            "memory-automatic" => {
                kept.automatic = field("value") == "on";
                Ok(())
            }
            _ => Err(Refusal::Unknown),
        });
        let said = match changed {
            Ok(Ok(())) => return true,
            Ok(Err(Refusal::Secret)) => {
                "That looks like a password, a code or a card or account number. Keep it in the Key Vault instead."
            }
            Ok(Err(Refusal::Same(_))) => "The Memory Vault already holds that.",
            Ok(Err(Refusal::Full)) => "The Memory Vault is full. Delete a memory first.",
            Ok(Err(_)) => return false,
            Err(error) => {
                eprintln!("Sid: the Memory Vault could not be changed: {error}");
                return false;
            }
        };
        self.snapshot.status = Some((t(said).to_owned(), true));
        true
    }
}
