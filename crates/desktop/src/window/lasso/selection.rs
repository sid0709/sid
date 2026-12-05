use browser_core::LassoMode;
use engine_cef::PageRequest;
use serde_json::Value;

pub(in crate::window) struct Selection {
    pub mode: LassoMode,
    pub text: String,
    pub code: String,
    pub clip: Option<Clip>,
}

pub(in crate::window) struct Clip {
    x: f64,
    y: f64,
    width: f64,
    height: f64,
}

impl Selection {
    pub(super) fn text(value: &str) -> Self {
        Self {
            mode: LassoMode::Text,
            text: value.trim().chars().take(7000).collect(),
            code: String::new(),
            clip: None,
        }
    }

    pub(super) fn area(value: &Value) -> Option<Self> {
        let bounds = &value["clip"];
        let clip = Clip {
            x: bounds["x"].as_f64()?,
            y: bounds["y"].as_f64()?,
            width: bounds["width"].as_f64()?,
            height: bounds["height"].as_f64()?,
        };
        if clip.x < 0.
            || clip.y < 0.
            || !(8.0..=8192.0).contains(&clip.width)
            || !(8.0..=8192.0).contains(&clip.height)
        {
            return None;
        }
        Some(Self {
            mode: LassoMode::Area,
            text: value["text"]
                .as_str()
                .unwrap_or_default()
                .trim()
                .chars()
                .take(7000)
                .collect(),
            code: value["code"]
                .as_str()
                .unwrap_or_default()
                .chars()
                .take(7000)
                .collect(),
            clip: Some(clip),
        })
    }
}

impl Clip {
    /// A box the page gave, when it is one a capture can take.
    pub(in crate::window) fn from_box(value: &serde_json::Value) -> Option<Self> {
        let clip = Self {
            x: value["x"].as_f64()?,
            y: value["y"].as_f64()?,
            width: value["width"].as_f64()?,
            height: value["height"].as_f64()?,
        };
        (clip.x >= 0.
            && clip.y >= 0.
            && (8.0..=8192.0).contains(&clip.width)
            && (8.0..=8192.0).contains(&clip.height))
        .then_some(clip)
    }

    pub(in crate::window) fn request(self) -> PageRequest {
        PageRequest::LassoPicture {
            x: self.x,
            y: self.y,
            width: self.width,
            height: self.height,
        }
    }
}
