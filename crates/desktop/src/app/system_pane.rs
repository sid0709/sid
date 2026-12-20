#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum SystemPane {
    Captions,
    Trackpad,
    Accessibility,
    /// Which apps may use the camera.
    Camera,
    /// Which apps may use the microphone.
    Microphone,
    /// Which apps may turn speech into text with Apple's recognizer, as voice input does.
    SpeechRecognition,
    /// Which apps may read other apps' data, such as Chrome's.
    FullDiskAccess,
}

/// How an app gets into one of System Settings' privacy lists on macOS.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Entry {
    /// The list has a + and takes an app dropped on it, as Full Disk Access does (and Accessibility, Screen
    /// Recording, Input Monitoring and Bluetooth would, should Sid ask for them).
    Drop,
    /// The list shows only the apps that asked macOS, each with its switch, and takes none dropped on it: the
    /// camera, the microphone, speech recognition.
    Switch,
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

    /// How Sid gets into the pane's privacy list on macOS; none for a pane that is not such a list, or off macOS.
    /// Sid shows a card under System Settings for either kind (`app::permission_guide`): one to drag Sid in with, or
    /// one that points at Sid's switch.
    pub(crate) fn entry(self) -> Option<Entry> {
        if !cfg!(target_os = "macos") {
            return None;
        }
        match self {
            Self::FullDiskAccess => Some(Entry::Drop),
            Self::Camera | Self::Microphone | Self::SpeechRecognition => Some(Entry::Switch),
            Self::Captions | Self::Trackpad | Self::Accessibility => None,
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
            ("macos", Self::SpeechRecognition) => Some(
                "x-apple.systempreferences:com.apple.preference.security?Privacy_SpeechRecognition",
            ),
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
