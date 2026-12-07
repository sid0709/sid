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

    /// Allows or blocks a permission for a site, or, with `None`, goes back to asking for it. A
    /// site left with nothing set has no rule kept.
    pub fn set_permission(
        &mut self,
        origin: &str,
        permission: SitePermission,
        choice: Option<bool>,
    ) {
        match choice {
            Some(allow) => {
                self.rules
                    .entry(origin.to_owned())
                    .or_default()
                    .permissions
                    .insert(permission, allow);
            }
            None => {
                if let Some(rule) = self.rules.get_mut(origin) {
                    rule.permissions.remove(&permission);
                }
            }
        }
        self.forget_empty_rule(origin);
    }

    /// Goes back to asking for every permission of a site, and leaves the other settings of the
    /// site as they are. Returns whether the site had any permission set.
    pub fn reset_permissions(&mut self, origin: &str) -> bool {
        let Some(rule) = self.rules.get_mut(origin) else {
            return false;
        };
        let had_any = !rule.permissions.is_empty();
        rule.permissions.clear();
        self.forget_empty_rule(origin);
        had_any
    }

    fn forget_empty_rule(&mut self, origin: &str) {
        if self
            .rules
            .get(origin)
            .is_some_and(|rule| *rule == SiteRule::default())
        {
            self.rules.remove(origin);
        }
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

    #[test]
    fn a_permission_is_allowed_blocked_or_asked_for_again() {
        const MEET: &str = "https://meet.example";
        let mut site = SitePreferences::default();
        site.set_permission(MEET, SitePermission::Camera, Some(true));
        assert!(site.rules[MEET].permissions[&SitePermission::Camera]);
        site.set_permission(MEET, SitePermission::Camera, Some(false));
        assert!(!site.rules[MEET].permissions[&SitePermission::Camera]);
        site.set_permission(MEET, SitePermission::Camera, None);
        assert!(
            site.rules.is_empty(),
            "a site with nothing set keeps no rule"
        );
        // Asking again for what was never set changes nothing.
        site.set_permission(MEET, SitePermission::Microphone, None);
        assert!(site.rules.is_empty());
    }

    #[test]
    fn resetting_permissions_keeps_the_rest_of_a_sites_rule() {
        const SITE: &str = "https://a.example";
        let mut site = SitePreferences::default();
        site.rules.insert(
            SITE.into(),
            SiteRule {
                javascript: Some(false),
                ..SiteRule::default()
            },
        );
        site.set_permission(SITE, SitePermission::Camera, Some(true));
        site.set_permission(SITE, SitePermission::Microphone, Some(false));
        assert!(site.reset_permissions(SITE));
        assert_eq!(site.rules[SITE].javascript, Some(false));
        assert!(site.rules[SITE].permissions.is_empty());
        assert!(!site.reset_permissions(SITE), "nothing was left to reset");
        assert!(!site.reset_permissions("https://b.example"));
        // A site with only permissions set has no rule left once they are reset.
        site.set_permission("https://b.example", SitePermission::Location, Some(true));
        assert!(site.reset_permissions("https://b.example"));
        assert!(!site.rules.contains_key("https://b.example"));
    }
}
