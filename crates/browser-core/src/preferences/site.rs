use std::collections::{BTreeMap, BTreeSet};

#[derive(Clone, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
#[serde(default)]
pub struct SitePreferences {
    pub javascript: bool,
    pub images: bool,
    pub popups: bool,
    pub download_pdf: bool,
    pub rules: BTreeMap<String, SiteRule>,
    pub blocked: BTreeSet<SitePermission>,
    pub cookie_exceptions: BTreeSet<String>,
}

impl Default for SitePreferences {
    fn default() -> Self {
        Self {
            javascript: true,
            images: true,
            popups: false,
            download_pdf: false,
            rules: BTreeMap::new(),
            blocked: BTreeSet::new(),
            cookie_exceptions: BTreeSet::new(),
        }
    }
}

#[derive(Clone, Debug, Default, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
#[serde(default)]
pub struct SiteRule {
    pub javascript: Option<bool>,
    pub images: Option<bool>,
    pub popups: Option<bool>,
    pub permissions: BTreeMap<SitePermission, bool>,
}

#[derive(
    Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, serde::Serialize, serde::Deserialize,
)]
pub enum SitePermission {
    Location,
    Camera,
    Microphone,
    Notifications,
    Clipboard,
    AutomaticDownloads,
    Midi,
    FileEditing,
    LocalFonts,
    WindowManagement,
    IdleDetection,
    ThirdPartyStorage,
    Sound,
}

impl SitePermission {
    pub const ALL: [(Self, &'static str, &'static str); 13] = [
        (Self::Location, "location", "Location"),
        (Self::Camera, "camera", "Camera"),
        (Self::Microphone, "microphone", "Microphone"),
        (Self::Notifications, "notifications", "Notifications"),
        (Self::Clipboard, "clipboard", "Clipboard"),
        (
            Self::AutomaticDownloads,
            "automatic-downloads",
            "Automatic downloads",
        ),
        (Self::Midi, "midi", "MIDI devices"),
        (Self::FileEditing, "file-editing", "File editing"),
        (Self::LocalFonts, "local-fonts", "Fonts on your computer"),
        (
            Self::WindowManagement,
            "window-management",
            "Window management",
        ),
        (Self::IdleDetection, "idle-detection", "Device use"),
        (
            Self::ThirdPartyStorage,
            "third-party-storage",
            "Cookies and site data across sites",
        ),
        (Self::Sound, "sound", "Sound"),
    ];

    pub fn from_key(key: &str) -> Option<Self> {
        Self::ALL
            .iter()
            .find(|entry| entry.1 == key)
            .map(|entry| entry.0)
    }
}
