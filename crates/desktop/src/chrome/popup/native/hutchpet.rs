//! The HutchPet's menu, a right click on the sloth: open the agent, a dance, who plays it and how big it stands,
//! back to its corner, its card in Settings, and hiding it. Every entry runs on the browser window the sloth speaks
//! for, and what it changes is that window's profile's preferences, as Settings > Appearance changes them
//! (`app::hutchpet`).

use browser_core::{HutchPetPreferences, PetCharacter, PetSize};

use crate::app::hutchpet;

use super::{Entry, Entry::Separator};

pub(super) fn entries(pet: HutchPetPreferences) -> Vec<Entry> {
    let characters = PetCharacter::OPTIONS
        .iter()
        .map(|&(character, _, name)| {
            Entry::item(name, move |browser, _, cx| {
                hutchpet::change(browser, cx, |pet| pet.character = character);
            })
            .checked(pet.character == character)
        })
        .collect();
    let sizes = PetSize::OPTIONS
        .iter()
        .map(|&(size, _, name)| {
            Entry::item(name, move |browser, _, cx| {
                hutchpet::change(browser, cx, |pet| pet.size = size);
            })
            .checked(pet.size == size)
        })
        .collect();
    vec![
        Entry::item("Open Agent", hutchpet::open_agent),
        Entry::item("Dance", |_, _, cx| hutchpet::dance(cx)),
        Separator,
        Entry::Submenu("Character", characters),
        Entry::Submenu("Size", sizes),
        Entry::item("Move Back to the Corner", |_, _, cx| hutchpet::put_back(cx)),
        Separator,
        Entry::item("HutchPet Settings…", hutchpet::open_settings),
        Entry::item("Hide HutchPet", |browser, _, cx| {
            hutchpet::change(browser, cx, |pet| pet.shown = false);
        }),
    ]
}

#[cfg(test)]
mod tests {
    use super::*;

    fn titles(entries: &[Entry]) -> Vec<String> {
        entries
            .iter()
            .map(|entry| match entry {
                Entry::Item(item) => item.title.to_string(),
                Entry::Separator => "-".into(),
                Entry::Submenu(title, _) => format!("{title} >"),
            })
            .collect()
    }

    fn checked(entries: &[Entry], submenu: &str) -> Vec<String> {
        entries
            .iter()
            .find_map(|entry| match entry {
                Entry::Submenu(title, children) if *title == submenu => Some(children),
                _ => None,
            })
            .expect("the submenu is there")
            .iter()
            .filter_map(|entry| match entry {
                Entry::Item(item) if item.checked => Some(item.title.to_string()),
                _ => None,
            })
            .collect()
    }

    #[test]
    fn the_menu_opens_the_agent_dances_changes_the_sloth_and_hides_it() {
        let entries = entries(HutchPetPreferences::default());
        assert_eq!(
            titles(&entries),
            [
                "Open Agent",
                "Dance",
                "-",
                "Character >",
                "Size >",
                "Move Back to the Corner",
                "-",
                "HutchPet Settings…",
                "Hide HutchPet",
            ]
        );
        assert!(entries.iter().all(|entry| match entry {
            Entry::Item(item) => item.enabled,
            _ => true,
        }));
    }

    #[test]
    fn the_character_and_the_size_chosen_are_checked() {
        let entries = entries(HutchPetPreferences::default());
        assert_eq!(checked(&entries, "Character"), ["Male"]);
        assert_eq!(checked(&entries, "Size"), ["Medium"]);
        let entries = entries_of(PetCharacter::Female, PetSize::Large);
        assert_eq!(checked(&entries, "Character"), ["Female"]);
        assert_eq!(checked(&entries, "Size"), ["Large"]);
    }

    fn entries_of(character: PetCharacter, size: PetSize) -> Vec<Entry> {
        entries(HutchPetPreferences {
            character,
            size,
            ..Default::default()
        })
    }
}
