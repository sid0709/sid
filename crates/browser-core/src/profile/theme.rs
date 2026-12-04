use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Deserialize, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum Theme {
    #[default]
    System,
    Light,
    Dark,
}

impl Theme {
    pub fn is_light(self, system_light: bool) -> bool {
        match self {
            Self::System => system_light,
            Self::Light => true,
            Self::Dark => false,
        }
    }

    pub fn key(self) -> &'static str {
        match self {
            Self::System => "system",
            Self::Light => "light",
            Self::Dark => "dark",
        }
    }

    pub fn from_key(key: &str) -> Option<Self> {
        match key {
            "system" => Some(Self::System),
            "light" => Some(Self::Light),
            "dark" => Some(Self::Dark),
            _ => None,
        }
    }
}

#[derive(Deserialize)]
pub(super) struct StoredProfile {
    #[serde(flatten)]
    profile: super::Profile,
    #[serde(default)]
    light: bool,
    #[serde(default)]
    follow_system_theme: bool,
}

impl StoredProfile {
    pub(super) fn into_profile(self) -> super::Profile {
        let mut profile = self.profile;
        // Older profiles stored Dark by default. A stored Light override was an explicit choice.
        if profile.theme == Theme::System && self.light && !self.follow_system_theme {
            profile.theme = Theme::Light;
        }
        profile
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn decode(json: &str) -> Theme {
        serde_json::from_str::<StoredProfile>(json)
            .unwrap()
            .into_profile()
            .theme
    }

    #[test]
    fn the_old_dark_default_migrates_to_system() {
        assert_eq!(
            decode(r#"{"light":false,"follow_system_theme":false}"#),
            Theme::System
        );
        assert_eq!(
            decode(r#"{"light":true,"follow_system_theme":true}"#),
            Theme::System
        );
        assert_eq!(
            decode(r#"{"light":true,"follow_system_theme":false}"#),
            Theme::Light
        );
        assert_eq!(decode(r#"{"theme":"dark"}"#), Theme::Dark);
    }

    #[test]
    fn system_lighting_is_resolved_without_changing_the_preference() {
        assert!(Theme::System.is_light(true));
        assert!(!Theme::System.is_light(false));
        assert!(Theme::Light.is_light(false));
        assert!(!Theme::Dark.is_light(true));
    }
}
