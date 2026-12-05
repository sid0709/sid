#[derive(Clone, Copy)]
pub(crate) enum SystemPane {
    Captions,
    Trackpad,
    Accessibility,
    /// Which apps may use the camera.
    Camera,
    /// Which apps may use the microphone.
    Microphone,
}

impl SystemPane {
    pub(crate) fn from_key(key: &str) -> Option<Self> {
        match key {
            "captions" => Some(Self::Captions),
            "trackpad" => Some(Self::Trackpad),
            "accessibility" => Some(Self::Accessibility),
            "camera" => Some(Self::Camera),
            "microphone" => Some(Self::Microphone),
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
            ("macos", Self::Camera) => {
                Some("x-apple.systempreferences:com.apple.preference.security?Privacy_Camera")
            }
            ("macos", Self::Microphone) => {
                Some("x-apple.systempreferences:com.apple.preference.security?Privacy_Microphone")
            }
            ("windows", Self::Camera) => Some("ms-settings:privacy-webcam"),
            ("windows", Self::Microphone) => Some("ms-settings:privacy-microphone"),
            ("windows", Self::Captions) => Some("ms-settings:easeofaccess-closedcaptioning"),
            ("windows", Self::Accessibility) => Some("ms-settings:easeofaccess"),
            _ => None,
        }
    }
}
