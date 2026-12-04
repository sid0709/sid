#[derive(Clone, Copy)]
pub(crate) enum SystemPane {
    Captions,
    Trackpad,
    Accessibility,
}

impl SystemPane {
    pub(crate) fn from_key(key: &str) -> Option<Self> {
        match key {
            "captions" => Some(Self::Captions),
            "trackpad" => Some(Self::Trackpad),
            "accessibility" => Some(Self::Accessibility),
            _ => None,
        }
    }

    pub(crate) fn address(self) -> Option<&'static str> {
        match (std::env::consts::OS, self) {
            ("macos", Self::Captions) => Some(
                "x-apple.systempreferences:com.apple.Accessibility-Settings.extension?Captions",
            ),
            ("macos", Self::Trackpad) => {
                Some("x-apple.systempreferences:com.apple.Trackpad-Settings.extension")
            }
            ("macos", Self::Accessibility) => {
                Some("x-apple.systempreferences:com.apple.Accessibility-Settings.extension")
            }
            ("windows", Self::Captions) => Some("ms-settings:easeofaccess-closedcaptioning"),
            ("windows", Self::Accessibility) => Some("ms-settings:easeofaccess"),
            _ => None,
        }
    }
}
