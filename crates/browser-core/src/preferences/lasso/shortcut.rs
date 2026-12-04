use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum LassoMode {
    Text,
    Area,
}

impl LassoMode {
    pub fn from_key(key: &str) -> Option<Self> {
        match key {
            "text" => Some(Self::Text),
            "area" => Some(Self::Area),
            _ => None,
        }
    }

    pub fn key(self) -> &'static str {
        match self {
            Self::Text => "text",
            Self::Area => "area",
        }
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum LassoHotkey {
    #[default]
    Alt,
    Control,
    Meta,
    Shift,
    Off,
}

impl LassoHotkey {
    pub const OPTIONS: [(Self, &'static str, &'static str); 5] = [
        (
            Self::Alt,
            "alt",
            if cfg!(target_os = "macos") {
                "Option twice"
            } else {
                "Alt twice"
            },
        ),
        (Self::Control, "control", "Control twice"),
        (
            Self::Meta,
            "meta",
            if cfg!(target_os = "macos") {
                "Command twice"
            } else {
                "Meta twice"
            },
        ),
        (Self::Shift, "shift", "Shift twice"),
        (Self::Off, "off", "Off"),
    ];

    pub fn key(self) -> &'static str {
        Self::OPTIONS
            .into_iter()
            .find(|(value, _, _)| *value == self)
            .map_or("off", |(_, key, _)| key)
    }

    pub fn from_key(key: &str) -> Option<Self> {
        Self::OPTIONS
            .into_iter()
            .find(|(_, value, _)| *value == key)
            .map(|(value, _, _)| value)
    }
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct LassoShortcut {
    pub id: u32,
    pub mode: LassoMode,
    pub name: String,
    pub prompt: String,
    pub copy_answer: bool,
    #[serde(default)]
    pub prefer_page_code: bool,
}

impl LassoShortcut {
    pub fn new(
        id: u32,
        mode: LassoMode,
        name: &str,
        prompt: &str,
        copy_answer: bool,
    ) -> Option<Self> {
        let name = name.trim();
        let prompt = prompt.trim();
        if name.is_empty()
            || name.chars().count() > 50
            || name.chars().any(char::is_control)
            || prompt.is_empty()
            || prompt.chars().count() > 1000
        {
            return None;
        }
        Some(Self {
            id,
            mode,
            name: name.into(),
            prompt: prompt.into(),
            copy_answer,
            prefer_page_code: false,
        })
    }
}

pub(super) fn defaults() -> Vec<LassoShortcut> {
    [
        (LassoMode::Text, "Summarize", "Summarize what I picked in a few short sentences, in {language}. Keep the facts and names.", false),
        (LassoMode::Text, "Translate", "Translate what I picked into {language}. Reply with the translation only.", false),
        (LassoMode::Area, "Copy code", "Return only the code in this part of the page, exactly as it appears, in one code block.", true),
        (LassoMode::Area, "Search image", "Describe what is in this picture and suggest search terms to find its original, in {language}.", false),
    ].into_iter().enumerate().map(|(index, (mode, name, prompt, copy_answer))| LassoShortcut {
        id: index as u32 + 1, mode, name: name.into(), prompt: prompt.into(), copy_answer, prefer_page_code: copy_answer,
    }).collect()
}
