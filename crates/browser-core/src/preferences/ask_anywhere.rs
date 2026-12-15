//! The keys that ask Sid from any app (macOS): a few choices, none that macOS keeps for itself
//! (⌘Space is Spotlight, ⌃Space and ⌃⌥Space switch input sources, ⌃⌘Space is the emoji picker).

use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum AskAnywhere {
    Off,
    #[default]
    OptionShiftSpace,
    OptionSpace,
    ShiftCommandSpace,
}

impl AskAnywhere {
    /// The choices, in the order Settings lists them.
    pub const CHOICES: [Self; 4] = [
        Self::OptionShiftSpace,
        Self::OptionSpace,
        Self::ShiftCommandSpace,
        Self::Off,
    ];

    /// The choice's name in a form and in the profile.
    pub fn key(self) -> &'static str {
        match self {
            Self::Off => "off",
            Self::OptionShiftSpace => "option-shift-space",
            Self::OptionSpace => "option-space",
            Self::ShiftCommandSpace => "shift-command-space",
        }
    }

    pub fn from_key(key: &str) -> Option<Self> {
        Self::CHOICES.into_iter().find(|choice| choice.key() == key)
    }

    /// The keys as a Mac writes them.
    pub fn label(self) -> &'static str {
        match self {
            Self::Off => "Off",
            Self::OptionShiftSpace => "⌥⇧Space",
            Self::OptionSpace => "⌥Space",
            Self::ShiftCommandSpace => "⇧⌘Space",
        }
    }

    /// Carbon's key code and modifiers for the keys: Space is 49, ⌘ is 0x0100, ⇧ 0x0200 and ⌥
    /// 0x0800 (`RegisterEventHotKey`). None when it is off.
    pub fn carbon(self) -> Option<(u32, u32)> {
        const SPACE: u32 = 49;
        const COMMAND: u32 = 0x0100;
        const SHIFT: u32 = 0x0200;
        const OPTION: u32 = 0x0800;
        match self {
            Self::Off => None,
            Self::OptionShiftSpace => Some((SPACE, OPTION | SHIFT)),
            Self::OptionSpace => Some((SPACE, OPTION)),
            Self::ShiftCommandSpace => Some((SPACE, SHIFT | COMMAND)),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn it_is_on_by_default_and_each_choice_reads_back_by_its_key() {
        assert_eq!(AskAnywhere::default(), AskAnywhere::OptionShiftSpace);
        for choice in AskAnywhere::CHOICES {
            assert_eq!(AskAnywhere::from_key(choice.key()), Some(choice));
            let stored = serde_json::to_string(&choice).unwrap();
            assert_eq!(stored, format!("\"{}\"", choice.key()));
            assert_eq!(
                serde_json::from_str::<AskAnywhere>(&stored).unwrap(),
                choice
            );
        }
        assert_eq!(AskAnywhere::from_key("command-space"), None);
        assert_eq!(AskAnywhere::Off.carbon(), None);
        assert_eq!(AskAnywhere::OptionShiftSpace.carbon(), Some((49, 0x0a00)));
    }
}
