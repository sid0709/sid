mod shortcut;

use serde::{Deserialize, Serialize};

pub use shortcut::{LassoHotkey, LassoMode, LassoShortcut};

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct LassoPreferences {
    pub selection: bool,
    pub area: bool,
    pub selection_prompt: String,
    pub area_prompt: String,
    pub hotkey: LassoHotkey,
    pub shortcuts: Vec<LassoShortcut>,
    pub next_shortcut: u32,
}

impl Default for LassoPreferences {
    fn default() -> Self {
        Self {
            selection: true,
            area: true,
            selection_prompt: "Explain this selection.".into(),
            area_prompt: "Summarize this part of the page.".into(),
            hotkey: Default::default(),
            shortcuts: shortcut::defaults(),
            next_shortcut: 5,
        }
    }
}
