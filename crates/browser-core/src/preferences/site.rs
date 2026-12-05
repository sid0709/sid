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
    /// Selectors of the elements a person hid, by host.
    pub hidden_elements: BTreeMap<String, Vec<String>>,
}

/// Hidden elements a site keeps at most.
const HIDDEN_PER_SITE: usize = 100;

impl SitePreferences {
    /// Remembers an element hidden on `host`. Returns whether it is new.
    pub fn hide_element(&mut self, host: &str, selector: &str) -> bool {
        let selector = selector.trim();
        if selector.is_empty() || selector.len() > 400 {
            return false;
        }
        let hidden = self
            .hidden_elements
            .entry(host.to_ascii_lowercase())
            .or_default();
        if hidden.iter().any(|known| known == selector) || hidden.len() >= HIDDEN_PER_SITE {
            return false;
        }
        hidden.push(selector.to_owned());
        true
    }

    /// Shows the elements hidden on `host` again. Returns whether any were.
    pub fn show_hidden(&mut self, host: &str) -> bool {
        self.hidden_elements
            .remove(&host.to_ascii_lowercase())
            .is_some()
    }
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
            hidden_elements: BTreeMap::new(),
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn hidden_elements_are_kept_once_per_site() {
        let mut site = SitePreferences::default();
        assert!(site.hide_element("Example.com", "#promo"));
        assert!(!site.hide_element("example.com", "#promo"));
        assert!(!site.hide_element("example.com", "  "));
        assert_eq!(site.hidden_elements["example.com"], ["#promo"]);
        assert!(site.show_hidden("example.com"));
        assert!(!site.show_hidden("example.com"));
    }
}
