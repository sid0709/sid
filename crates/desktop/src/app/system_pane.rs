#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum SystemPane {
    Captions,
    Trackpad,
    Accessibility,
    /// Which apps may use the camera.
    Camera,
    /// Which apps may use the microphone.
    Microphone,
    /// Which apps may read other apps' data, such as Chrome's.
    FullDiskAccess,
}

impl SystemPane {
    pub(crate) fn from_key(key: &str) -> Option<Self> {
        match key {
            "captions" => Some(Self::Captions),
            "trackpad" => Some(Self::Trackpad),
            "accessibility" => Some(Self::Accessibility),
            "camera" => Some(Self::Camera),
            "microphone" => Some(Self::Microphone),
            "full-disk-access" => Some(Self::FullDiskAccess),
            _ => None,
        }
    }

    /// Whether the pane's list takes an app dropped on it, as System Settings' privacy lists with a + do: Sid then
    /// shows a card to drag itself in with (`app::permission_guide`).
    pub(crate) fn takes_dropped_apps(self) -> bool {
        cfg!(target_os = "macos") && matches!(self, Self::FullDiskAccess)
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
            ("macos", Self::FullDiskAccess) => {
                Some("x-apple.systempreferences:com.apple.preference.security?Privacy_AllFiles")
            }
            ("windows", Self::Camera) => Some("ms-settings:privacy-webcam"),
            ("windows", Self::Microphone) => Some("ms-settings:privacy-microphone"),
            ("windows", Self::Captions) => Some("ms-settings:easeofaccess-closedcaptioning"),
            ("windows", Self::Accessibility) => Some("ms-settings:easeofaccess"),
            _ => None,
        }
    }
}
