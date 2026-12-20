//! The HutchPet's preferences: whether Sid's sloth floats over the desktop, who plays it, and how big it stands.

use serde::{Deserialize, Serialize};

/// Sid's sloth in a small window over every app, acting out what the agent does (the `hutchpet` crate).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct HutchPetPreferences {
    /// Shown unless turned off.
    pub shown: bool,
    pub character: PetCharacter,
    pub size: PetSize,
}

impl Default for HutchPetPreferences {
    fn default() -> Self {
        Self {
            shown: true,
            character: PetCharacter::Male,
            size: PetSize::Medium,
        }
    }
}

/// Who plays the sloth.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum PetCharacter {
    #[default]
    Male,
    Female,
}

impl PetCharacter {
    /// Each one, with the key Settings sends and its name.
    pub const OPTIONS: [(Self, &'static str, &'static str); 2] = [
        (Self::Male, "male", "Male"),
        (Self::Female, "female", "Female"),
    ];

    pub fn key(self) -> &'static str {
        Self::OPTIONS
            .iter()
            .find(|(character, _, _)| *character == self)
            .map_or("male", |(_, key, _)| *key)
    }

    pub fn from_key(key: &str) -> Option<Self> {
        Self::OPTIONS
            .iter()
            .find(|(_, name, _)| *name == key)
            .map(|(character, _, _)| *character)
    }
}

/// How big the sloth stands on the screen.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum PetSize {
    Small,
    #[default]
    Medium,
    Large,
}

impl PetSize {
    /// Each one, with the key Settings sends and its name.
    pub const OPTIONS: [(Self, &'static str, &'static str); 3] = [
        (Self::Small, "small", "Small"),
        (Self::Medium, "medium", "Medium"),
        (Self::Large, "large", "Large"),
    ];

    pub fn key(self) -> &'static str {
        Self::OPTIONS
            .iter()
            .find(|(size, _, _)| *size == self)
            .map_or("medium", |(_, key, _)| *key)
    }

    pub fn from_key(key: &str) -> Option<Self> {
        Self::OPTIONS
            .iter()
            .find(|(_, name, _)| *name == key)
            .map(|(size, _, _)| *size)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_sloth_is_shown_by_default_and_a_profile_without_the_setting_reads_as_the_default() {
        assert_eq!(
            HutchPetPreferences::default(),
            HutchPetPreferences {
                shown: true,
                character: PetCharacter::Male,
                size: PetSize::Medium,
            }
        );
        let read: HutchPetPreferences = serde_json::from_str("{}").unwrap();
        assert_eq!(read, HutchPetPreferences::default());
        let female: HutchPetPreferences =
            serde_json::from_str(r#"{"shown":false,"character":"female"}"#).unwrap();
        assert!(!female.shown);
        assert_eq!(female.character, PetCharacter::Female);
        assert_eq!(female.size, PetSize::Medium);
    }

    #[test]
    fn a_character_goes_to_its_key_and_back() {
        for (character, key, _) in PetCharacter::OPTIONS {
            assert_eq!(character.key(), key);
            assert_eq!(PetCharacter::from_key(key), Some(character));
        }
        assert_eq!(PetCharacter::from_key("robot"), None);
        for (size, key, _) in PetSize::OPTIONS {
            assert_eq!(size.key(), key);
            assert_eq!(PetSize::from_key(key), Some(size));
        }
        assert_eq!(PetSize::from_key("huge"), None);
    }
}
