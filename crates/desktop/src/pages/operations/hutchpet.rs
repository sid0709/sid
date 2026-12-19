//! What Settings > Appearance asks of the HutchPet: every change is to the profile's preferences.

use browser_core::PetCharacter;

use crate::pages::PageSnapshot;

impl PageSnapshot {
    pub(super) fn change_hutchpet(&mut self, action: &str, value: &str) -> bool {
        let pet = &mut self.preferences.hutchpet;
        match action {
            "hutchpet" => {
                let Some(shown) = super::toggle(value) else {
                    return false;
                };
                pet.shown = shown;
            }
            "hutchpet-character" => {
                let Some(character) = PetCharacter::from_key(value) else {
                    return false;
                };
                pet.character = character;
            }
            _ => return false,
        }
        true
    }
}

#[cfg(test)]
mod tests {
    use browser_core::{PetCharacter, Profile};

    use crate::pages::PageSnapshot;

    fn snapshot() -> PageSnapshot {
        crate::pages::snapshot(&Profile::default(), false, "", "", false, true)
    }

    #[test]
    fn the_sloth_is_shown_until_turned_off_and_either_character_can_play_it() {
        let mut snap = snapshot();
        assert!(snap.preferences.hutchpet.shown);
        assert!(snap.change_hutchpet("hutchpet", "off"));
        assert!(!snap.preferences.hutchpet.shown);
        assert!(snap.change_hutchpet("hutchpet", "on"));
        assert!(snap.preferences.hutchpet.shown);
        assert_eq!(snap.preferences.hutchpet.character, PetCharacter::Male);
        assert!(snap.change_hutchpet("hutchpet-character", "female"));
        assert_eq!(snap.preferences.hutchpet.character, PetCharacter::Female);
    }

    #[test]
    fn an_unknown_value_or_key_changes_nothing() {
        let mut snap = snapshot();
        assert!(!snap.change_hutchpet("hutchpet", "maybe"));
        assert!(!snap.change_hutchpet("hutchpet-character", "robot"));
        assert!(!snap.change_hutchpet("hutchpet-size", "big"));
        assert_eq!(snap.preferences.hutchpet, Default::default());
    }
}
