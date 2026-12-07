use std::{io, path::Path};

use serde::{Deserialize, Serialize};

use crate::session::{load_json, save_json};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct RuntimePreferences {
    pub graphics_acceleration: bool,
    pub background_apps: bool,
    pub exclude_from_capture: bool,
    pub secure_dns: SecureDns,
    /// The language of Sid's own menus and bars, read at launch.
    pub ui_language: UiLanguage,
    /// Media plays only after the person interacts with the page, read at launch.
    pub block_autoplay: bool,
    /// Sid's panels and tabs appear without sliding, as with the system's Reduce motion.
    pub reduce_motion: bool,
    /// How Chromium makes the pages, read at launch. Chrome style runs extensions.
    pub runtime_style: RuntimeStyle,
    /// The most memory, in megabytes, a page's scripts may use, read at launch; zero is
    /// Chromium's own. Every renderer shares the browser's command line, so the cap is for every
    /// profile and window, and a page that needs more stops working.
    pub js_heap_limit_mb: u32,
}

/// How Chromium makes a page. Chrome style has Chrome's extension system and its own pages;
/// Alloy style is what Sid used before extensions, and the only one Linux can host.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum RuntimeStyle {
    #[default]
    Chrome,
    Alloy,
}

impl RuntimeStyle {
    /// Whether this system can host a page of Chrome style: a Views window over the page on
    /// macOS, a native child window on Windows. Linux pages are painted by Sid from a windowless
    /// browser, which is always Alloy.
    pub const HOSTS_CHROME: bool = cfg!(any(target_os = "macos", target_os = "windows"));

    /// Each choice: its value in a form and in the environment.
    pub const OPTIONS: [(Self, &'static str); 2] =
        [(Self::Chrome, "chrome"), (Self::Alloy, "alloy")];

    pub fn from_key(key: &str) -> Option<Self> {
        let key = key.trim();
        Self::OPTIONS
            .into_iter()
            .find(|(_, word)| word.eq_ignore_ascii_case(key))
            .map(|(style, _)| style)
    }

    pub fn key(self) -> &'static str {
        Self::OPTIONS
            .into_iter()
            .find(|(style, _)| *style == self)
            .map_or("chrome", |(_, word)| word)
    }

    /// The style that runs: the word of `SID_RUNTIME_STYLE` when it names one, else this choice;
    /// Alloy where Chrome style cannot be hosted.
    pub fn effective(self, environment: Option<&str>, hosts_chrome: bool) -> Self {
        let style = environment.and_then(Self::from_key).unwrap_or(self);
        if hosts_chrome { style } else { Self::Alloy }
    }

    /// The environment's word for the style, `SID_RUNTIME_STYLE`, which wins over the setting.
    pub fn environment() -> Option<String> {
        std::env::var("SID_RUNTIME_STYLE").ok()
    }
}

/// The language of Sid's own screens.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum UiLanguage {
    /// The system's preferred language, when Sid speaks it; English otherwise.
    #[default]
    System,
    English,
    Korean,
}

impl UiLanguage {
    /// Each choice: its form value and its name, in its own language.
    pub const OPTIONS: [(Self, &'static str, &'static str); 3] = [
        (Self::System, "system", "Same as the system"),
        (Self::English, "en", "English"),
        (Self::Korean, "ko", "한국어"),
    ];

    pub fn from_key(key: &str) -> Option<Self> {
        Self::OPTIONS
            .into_iter()
            .find(|(_, word, _)| *word == key)
            .map(|(language, _, _)| language)
    }

    pub fn key(self) -> &'static str {
        Self::OPTIONS
            .into_iter()
            .find(|(language, _, _)| *language == self)
            .map_or("system", |(_, word, _)| word)
    }

    /// Whether Sid's screens are in Korean, given the system's preferred language tag, such
    /// as `ko-KR`.
    pub fn is_korean(self, system: Option<&str>) -> bool {
        match self {
            Self::Korean => true,
            Self::English => false,
            Self::System => system.is_some_and(|tag| {
                let tag = tag.trim().to_ascii_lowercase();
                tag == "ko" || tag.starts_with("ko-") || tag.starts_with("ko_")
            }),
        }
    }
}

impl Default for RuntimePreferences {
    fn default() -> Self {
        Self {
            graphics_acceleration: true,
            background_apps: cfg!(target_os = "macos"),
            exclude_from_capture: false,
            secure_dns: SecureDns::System,
            ui_language: UiLanguage::System,
            block_autoplay: false,
            reduce_motion: false,
            runtime_style: RuntimeStyle::Chrome,
            js_heap_limit_mb: 0,
        }
    }
}

/// The loopback port of Chromium's DevTools protocol for other programs (Puppeteer,
/// Playwright, `chrome://inspect`), when Sid is started with `SID_REMOTE_DEBUGGING_PORT` set
/// to 0 (an ephemeral port) or a port from 1024 to 65535. Off otherwise: any local program
/// could drive the browser through it.
pub fn remote_debugging_port() -> Option<u16> {
    debugging_port(std::env::var("SID_REMOTE_DEBUGGING_PORT").ok().as_deref())
}

/// Whether this Sid was started by `sid launch` for a program that owns it: the environment
/// says `SID_AUTOMATION=1` **and** names a data folder of its own (`SID_DATA_DIR`). The second
/// condition is the safety: the owner's real profile is never opened to programs without the
/// person's say-so, whatever the first variable says.
pub fn automation() -> bool {
    automation_in(
        std::env::var("SID_AUTOMATION").ok().as_deref(),
        std::env::var_os("SID_DATA_DIR").as_deref(),
    )
}

fn automation_in(flag: Option<&str>, data_dir: Option<&std::ffi::OsStr>) -> bool {
    flag == Some("1") && data_dir.is_some_and(|folder| !folder.is_empty())
}

/// Chromium switches an owned (automation) Sid adds so that it never waits for a person: the
/// operating system's credential store is replaced by a throw-away one. Each is a switch and
/// its value, if it has one.
pub fn automation_switches() -> &'static [(&'static str, Option<&'static str>)] {
    #[cfg(target_os = "macos")]
    {
        &[("use-mock-keychain", None)]
    }
    #[cfg(target_os = "linux")]
    {
        &[("password-store", Some("basic"))]
    }
    #[cfg(not(any(target_os = "macos", target_os = "linux")))]
    {
        &[]
    }
}

fn debugging_port(value: Option<&str>) -> Option<u16> {
    value?
        .trim()
        .parse()
        .ok()
        .filter(|port| *port == 0 || *port >= 1024)
}

impl RuntimePreferences {
    pub fn load(path: &Path) -> io::Result<Self> {
        Ok(load_json(path)?.unwrap_or_default())
    }

    pub fn save(&self, path: &Path) -> io::Result<()> {
        save_json(self, path)
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum SecureDns {
    #[default]
    System,
    Off,
    Automatic,
    Cloudflare,
    Google,
    Quad9,
}

impl SecureDns {
    pub const OPTIONS: [(Self, &'static str, &'static str); 6] = [
        (Self::System, "system", "Chromium default"),
        (Self::Off, "off", "Off"),
        (Self::Automatic, "automatic", "Automatic"),
        (Self::Cloudflare, "cloudflare", "Cloudflare"),
        (Self::Google, "google", "Google"),
        (Self::Quad9, "quad9", "Quad9"),
    ];

    pub fn key(self) -> &'static str {
        Self::OPTIONS
            .iter()
            .find(|(mode, _, _)| *mode == self)
            .map_or("system", |entry| entry.1)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn remote_debugging_takes_only_a_port_of_its_own() {
        assert_eq!(debugging_port(Some("0")), Some(0));
        assert_eq!(debugging_port(Some("9222")), Some(9222));
        assert_eq!(debugging_port(Some(" 9333 ")), Some(9333));
        assert_eq!(debugging_port(Some("80")), None);
        assert_eq!(debugging_port(Some("70000")), None);
        assert_eq!(debugging_port(Some("yes")), None);
        assert_eq!(debugging_port(None), None);
    }

    #[test]
    fn automation_needs_the_flag_and_a_data_folder_of_its_own() {
        use std::ffi::OsStr;
        assert!(automation_in(Some("1"), Some(OsStr::new("/tmp/sid-x"))));
        // The flag alone would open the person's own profile: it does not count.
        assert!(!automation_in(Some("1"), None));
        assert!(!automation_in(Some("1"), Some(OsStr::new(""))));
        assert!(!automation_in(Some("0"), Some(OsStr::new("/tmp/sid-x"))));
        assert!(!automation_in(Some("true"), Some(OsStr::new("/tmp/sid-x"))));
        assert!(!automation_in(None, Some(OsStr::new("/tmp/sid-x"))));
    }

    #[test]
    fn the_screens_follow_the_choice_or_the_system() {
        assert!(UiLanguage::Korean.is_korean(None));
        assert!(!UiLanguage::English.is_korean(Some("ko-KR")));
        assert!(UiLanguage::System.is_korean(Some("ko-KR")));
        assert!(UiLanguage::System.is_korean(Some("ko_KR.UTF-8")));
        assert!(!UiLanguage::System.is_korean(Some("en-US")));
        assert!(!UiLanguage::System.is_korean(Some("kok")));
        assert!(!UiLanguage::System.is_korean(None));
        assert_eq!(UiLanguage::from_key("ko"), Some(UiLanguage::Korean));
        assert_eq!(UiLanguage::Korean.key(), "ko");
        assert_eq!(UiLanguage::from_key("fr"), None);
    }

    #[test]
    fn pages_are_made_in_chrome_style_unless_told_otherwise() {
        assert_eq!(
            RuntimePreferences::default().runtime_style,
            RuntimeStyle::Chrome
        );
        assert_eq!(RuntimeStyle::from_key(" Alloy "), Some(RuntimeStyle::Alloy));
        assert_eq!(RuntimeStyle::from_key("CHROME"), Some(RuntimeStyle::Chrome));
        assert_eq!(RuntimeStyle::from_key("views"), None);
        for (style, word) in RuntimeStyle::OPTIONS {
            assert_eq!(style.key(), word);
            assert_eq!(RuntimeStyle::from_key(word), Some(style));
        }
    }

    #[test]
    fn the_environment_wins_and_a_system_that_cannot_host_chrome_gets_alloy() {
        let chosen = RuntimeStyle::Chrome;
        assert_eq!(chosen.effective(None, true), RuntimeStyle::Chrome);
        assert_eq!(chosen.effective(Some("alloy"), true), RuntimeStyle::Alloy);
        assert_eq!(
            RuntimeStyle::Alloy.effective(Some("chrome"), true),
            RuntimeStyle::Chrome
        );
        // A word that names no style is ignored.
        assert_eq!(
            RuntimeStyle::Alloy.effective(Some("views"), true),
            RuntimeStyle::Alloy
        );
        assert_eq!(chosen.effective(Some("chrome"), false), RuntimeStyle::Alloy);
        assert_eq!(
            RuntimeStyle::HOSTS_CHROME,
            cfg!(any(target_os = "macos", target_os = "windows"))
        );
    }

    #[test]
    fn the_style_is_saved_and_an_older_file_without_it_means_chrome() {
        let alloy = RuntimePreferences {
            runtime_style: RuntimeStyle::Alloy,
            ..RuntimePreferences::default()
        };
        let text = serde_json::to_string(&alloy).unwrap();
        assert!(text.contains("\"runtime_style\":\"alloy\""));
        let back: RuntimePreferences = serde_json::from_str(&text).unwrap();
        assert_eq!(back.runtime_style, RuntimeStyle::Alloy);
        let older: RuntimePreferences =
            serde_json::from_str("{\"graphics_acceleration\":false}").unwrap();
        assert_eq!(older.runtime_style, RuntimeStyle::Chrome);
        assert!(!older.graphics_acceleration);
    }

    #[test]
    fn the_script_memory_cap_is_off_until_chosen_and_is_saved() {
        assert_eq!(RuntimePreferences::default().js_heap_limit_mb, 0);
        let older: RuntimePreferences =
            serde_json::from_str("{\"graphics_acceleration\":false}").unwrap();
        assert_eq!(older.js_heap_limit_mb, 0);
        let capped = RuntimePreferences {
            js_heap_limit_mb: 1024,
            ..RuntimePreferences::default()
        };
        let text = serde_json::to_string(&capped).unwrap();
        let back: RuntimePreferences = serde_json::from_str(&text).unwrap();
        assert_eq!(back.js_heap_limit_mb, 1024);
    }
}
