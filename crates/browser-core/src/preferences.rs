mod account;
mod agent;
mod ask_anywhere;
mod agent_settings;
mod autofill;
mod downloads;
mod fingerprint;
mod history_text;
mod ip_protection;
mod languages;
mod lasso;
mod limits;
mod performance;
mod policy;
mod runtime;
mod search;
mod shields;
mod site;
mod theme;

use std::{
    collections::{BTreeMap, BTreeSet},
    path::PathBuf,
};

use serde::{Deserialize, Serialize};

pub use account::{AccountPreferences, PendingExtension};
pub use ask_anywhere::AskAnywhere;
pub use agent::{AgentNote, AgentPreferences, AgentViewMode, AnswerDepth};
pub use agent_settings::{AgentSettings, DEFAULT_AGENT_MODEL, model_id};
pub use autofill::AutofillPreferences;
pub use downloads::{AUTOMATIC_DOWNLOAD_TYPES, automatic_download_type};
pub use fingerprint::{
    EngineIdentity, FingerprintLevel, engine_identity, seed_from_bytes, valid_seed,
};
pub use history_text::HistoryTextPreferences;
pub use ip_protection::{IpProtection, IpProtectionMode};
pub use languages::{TRANSLATION_LANGUAGES, translation_language};
pub use lasso::{LassoHotkey, LassoMode, LassoPreferences, LassoShortcut};
pub use limits::{
    CPU_SLOWDOWNS, CustomNetwork, JS_HEAP_CHOICES_MB, MAX_JS_HEAP_MB, MAX_KBPS, MAX_LATENCY_MS,
    MIN_JS_HEAP_MB, MIN_KBPS, NetworkConditions, NetworkPreset, ResourceLimits, SLEEP_MINUTES,
    cpu_slowdown_factor, js_flags,
};
pub use performance::PerformancePreferences;
pub use policy::ManagedPolicy;
pub use runtime::{
    RuntimePreferences, RuntimeStyle, SecureDns, UiLanguage, automation, automation_switches,
    remote_debugging_port,
};
pub use search::{InactiveSearch, SiteSearch};
pub use shields::{ShieldPreferences, shield_host};
pub use site::{SitePermission, SitePreferences, SiteRule};
pub use theme::{ThemeTint, TintColor};

/// The toolbar's optional buttons, besides Home and Downloads, which the profile keeps.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct ToolbarButtons {
    pub forward: bool,
    /// The split view's button, after the navigation: a press opens a new tab beside the page, and
    /// while the page is in a split view it opens the menu of the two sides.
    pub split_view: bool,
    pub bookmarks: bool,
    pub history: bool,
    pub reading_list: bool,
    pub share: bool,
    pub extensions: bool,
    pub shields: bool,
    /// The Agent button; the agent stays a shortcut away when it is hidden.
    pub agent: bool,
}

impl Default for ToolbarButtons {
    fn default() -> Self {
        Self {
            forward: true,
            split_view: true,
            bookmarks: false,
            history: false,
            reading_list: false,
            share: false,
            extensions: true,
            shields: true,
            agent: true,
        }
    }
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct BrowserPreferences {
    pub account: AccountPreferences,
    pub home_url: String,
    pub open_startup_pages: bool,
    pub startup_pages: Vec<String>,
    pub new_tab_url: String,
    pub new_tab_search: bool,
    pub start_motion: StartMotion,
    pub two_shortcut_rows: bool,
    /// The start page has an Ask button that sends what is typed in its box to the agent.
    pub start_agent: bool,
    pub downloads: DownloadPreferences,
    pub web: WebPreferences,
    pub site_searches: Vec<SiteSearch>,
    pub site_searches_initialized: bool,
    pub inactive_searches: Vec<InactiveSearch>,
    pub dismissed_search_sites: Vec<String>,
    pub default_site_search: String,
    pub search_suggestions: bool,
    pub private_search_engine: Option<crate::SearchEngine>,
    pub agent: AgentPreferences,
    pub warn_on_quit: bool,
    /// ⌘Q quits at once. Off, the default: on a Mac ⌘Q is held for a moment to quit, as in
    /// Chrome, and a quick press only shows how.
    pub quit_at_once: bool,
    /// The keys that open a box to ask Sid from any app (macOS).
    pub ask_anywhere: AskAnywhere,
    /// The person turned automatic updates off. Unset, the default, as in Chrome: Sid looks for a
    /// newer release in the background through the profile's proxy, downloads and checks it, and
    /// puts it in place when Sid quits. Stored this way round so that a profile saved before
    /// updates were automatic reads as one that wants them (`auto_updates`).
    pub updates_off: bool,
    pub default_browser_dismissed: bool,
    pub autofill: AutofillPreferences,
    pub lasso: LassoPreferences,
    pub performance: PerformancePreferences,
    pub theme_tint: Option<ThemeTint>,
    pub tab_previews: TabPreviewPreferences,
    /// Sid's sloth floating over the desktop, acting out what the agent does.
    pub hutchpet: crate::HutchPetPreferences,
    /// Every AI feature is off for the profile: no agent panel, Full Agent, Lasso, AI tab
    /// grouping or Ask in the address bar, and no call to a model.
    pub ai_off: bool,
    pub history_text: HistoryTextPreferences,
    /// Cookies, site data, caches and visit history go when Sid quits.
    pub clear_on_exit: bool,
    pub toolbar: ToolbarButtons,
    /// Hold the right button and drag: back, forward, a new tab, close the tab. Off until turned on.
    pub gestures: crate::GesturePreferences,
}

impl BrowserPreferences {
    /// Sid keeps itself up to date for this profile: it looks for, downloads and installs a newer
    /// release without asking.
    pub fn auto_updates(&self) -> bool {
        !self.updates_off
    }
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct TabPreviewPreferences {
    pub images: bool,
    pub memory: bool,
}

impl Default for TabPreviewPreferences {
    fn default() -> Self {
        Self {
            images: true,
            memory: true,
        }
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum StartMotion {
    Cinematic,
    #[default]
    Quick,
    Still,
}

impl StartMotion {
    pub const OPTIONS: [(Self, &'static str, &'static str); 3] = [
        (Self::Cinematic, "cinematic", "Cinematic"),
        (Self::Quick, "quick", "Quick"),
        (Self::Still, "still", "Still"),
    ];

    pub fn key(self) -> &'static str {
        Self::OPTIONS
            .iter()
            .find(|(motion, _, _)| *motion == self)
            .map_or("quick", |(_, key, _)| *key)
    }
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct DownloadPreferences {
    pub directory: Option<PathBuf>,
    pub prompt: bool,
    pub show_on_completion: bool,
    pub auto_open_types: BTreeSet<String>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct WebPreferences {
    pub zoom: u16,
    pub site_zoom: BTreeMap<String, u16>,
    pub font_size: u8,
    pub minimum_font_size: u8,
    pub standard_font: String,
    pub serif_font: String,
    pub sans_serif_font: String,
    pub fixed_font: String,
    pub caret_browsing: bool,
    pub languages: Vec<String>,
    pub spellcheck: bool,
    pub page_translation: bool,
    pub translation_target: String,
    pub do_not_track: bool,
    pub https_only: bool,
    /// A page the dangerous-site lists name (phishing, malware) is not opened before the person
    /// has been warned. On unless the profile chose otherwise.
    pub safe_browsing: bool,
    /// A ring around the element that has the keyboard, on every page.
    pub focus_highlight: bool,
    /// Pages with no dark style of their own are drawn dark (Chromium's automatic dark mode).
    pub force_dark: bool,
    /// The browser the profile's pages are told they run in. Empty, Sid's own.
    pub user_agent: String,
    /// The time zone pages see, as an IANA name. Empty, the computer's.
    pub time_zone: String,
    /// How far Sid's own engine blurs what pages can measure about this computer (canvas, WebGL
    /// and audio read-backs, cores, fonts, the screen). Off until the person chooses; stock CEF
    /// ignores it.
    pub fingerprint: FingerprintLevel,
    /// The profile's own 64 random bits for the blurring, as 16 lowercase hex digits; made when
    /// the level first leaves Off and kept so that the same profile gives the same results every
    /// run. Never shared between profiles: a transfer neither exports nor imports it, and
    /// private windows do not use it.
    pub fingerprint_seed: String,
    /// Private windows hide their tabs and pages while Sid is in the background, until the
    /// person unlocks them.
    pub lock_private: bool,
    pub block_third_party_cookies: bool,
    pub preload_pages: bool,
    pub extended_preload: bool,
}

impl Default for WebPreferences {
    fn default() -> Self {
        Self {
            zoom: 100,
            site_zoom: BTreeMap::new(),
            font_size: 16,
            minimum_font_size: 0,
            standard_font: String::new(),
            serif_font: String::new(),
            sans_serif_font: String::new(),
            fixed_font: String::new(),
            caret_browsing: false,
            languages: Vec::new(),
            spellcheck: true,
            page_translation: true,
            translation_target: "ko".into(),
            do_not_track: false,
            https_only: false,
            safe_browsing: true,
            focus_highlight: false,
            force_dark: false,
            user_agent: String::new(),
            time_zone: String::new(),
            fingerprint: FingerprintLevel::Off,
            fingerprint_seed: String::new(),
            lock_private: false,
            // Safari, Firefox and Brave block them from the start; the sites that need one are
            // let through in the privacy page's exceptions. Profiles that already chose keep it.
            block_third_party_cookies: true,
            preload_pages: true,
            extended_preload: false,
        }
    }
}

/// Browsers a profile can present itself as, by key: its name and the user agent it sends.
pub const USER_AGENTS: [(&str, &str, &str); 5] = [
    (
        "chrome-windows",
        "Chrome on Windows",
        "Mozilla/5.0 (Windows NT 10.0; Win64; x64) AppleWebKit/537.36 (KHTML, like Gecko) Chrome/158.0.0.0 Safari/537.36",
    ),
    (
        "chrome-mac",
        "Chrome on a Mac",
        "Mozilla/5.0 (Macintosh; Intel Mac OS X 10_15_7) AppleWebKit/537.36 (KHTML, like Gecko) Chrome/158.0.0.0 Safari/537.36",
    ),
    (
        "safari-mac",
        "Safari on a Mac",
        "Mozilla/5.0 (Macintosh; Intel Mac OS X 10_15_7) AppleWebKit/605.1.15 (KHTML, like Gecko) Version/19.0 Safari/605.1.15",
    ),
    (
        "firefox-windows",
        "Firefox on Windows",
        "Mozilla/5.0 (Windows NT 10.0; Win64; x64; rv:146.0) Gecko/20100101 Firefox/146.0",
    ),
    (
        "safari-iphone",
        "Safari on an iPhone",
        "Mozilla/5.0 (iPhone; CPU iPhone OS 19_0 like Mac OS X) AppleWebKit/605.1.15 (KHTML, like Gecko) Version/19.0 Mobile/15E148 Safari/604.1",
    ),
];

/// Matches a preset even if its reduced Chrome version has a different major number.
pub fn user_agent_preset(agent: &str) -> Option<&'static str> {
    let chrome = reduced_chrome(agent);
    USER_AGENTS
        .iter()
        .find(|(_, _, known)| {
            *known == agent || chrome.is_some() && chrome == reduced_chrome(known)
        })
        .map(|(key, _, _)| *key)
}

fn reduced_chrome(agent: &str) -> Option<(&str, &str)> {
    let (prefix, version) = agent.split_once(" Chrome/")?;
    let (major, suffix) = version.split_once('.')?;
    (!major.is_empty()
        && major.bytes().all(|byte| byte.is_ascii_digit())
        && suffix.starts_with("0.0.0 "))
    .then_some((prefix, suffix))
}

/// Only the exact presets previously shipped by Sid are upgraded on profile load.
pub(crate) fn update_legacy_user_agent(agent: &mut String) {
    if agent.contains(" Chrome/156.0.0.0 ")
        && let Some(key) = user_agent_preset(agent)
        && let Some((_, _, current)) = USER_AGENTS.iter().find(|(known, _, _)| *known == key)
    {
        *agent = (*current).to_owned();
    }
}

/// A user agent a header can carry: printable ASCII, not too long.
pub fn valid_user_agent(value: &str) -> bool {
    value.len() <= 512 && value.bytes().all(|byte| (0x20..0x7f).contains(&byte))
}

/// An IANA time zone name, as `Europe/Paris` or `UTC`.
pub fn valid_time_zone(value: &str) -> bool {
    value.len() <= 64
        && value
            .bytes()
            .all(|byte| byte.is_ascii_alphanumeric() || b"/_+-".contains(&byte))
}

pub fn site_origin(input: &str) -> Option<String> {
    let input = input.trim();
    let address = if input.contains("://") {
        input.to_owned()
    } else {
        format!("https://{input}")
    };
    let address = crate::web_address(&address)?;
    Some(
        url::Url::parse(&address)
            .ok()?
            .origin()
            .ascii_serialization(),
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_chrome_preset_ignores_only_the_major_version() {
        let (key, _, preset) = USER_AGENTS[0];
        assert_eq!(user_agent_preset(preset), Some(key));
        assert_eq!(
            user_agent_preset(&preset.replace("/158.", "/160.")),
            Some(key)
        );
        assert_eq!(
            user_agent_preset(&preset.replace("/158.0.", "/158.1.")),
            None
        );
        assert_eq!(user_agent_preset(&format!("{preset} Custom")), None);
        assert_eq!(user_agent_preset(USER_AGENTS[2].2), Some(USER_AGENTS[2].0));
    }

    #[test]
    fn loading_a_profile_updates_legacy_presets_but_keeps_custom_agents() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("profile.json");
        let preset = USER_AGENTS[1].2;
        let older = preset.replace("/158.", "/156.");
        for (stored, loaded) in [
            (older.clone(), preset.to_owned()),
            (format!("{older} Custom"), format!("{older} Custom")),
            (
                preset.replace("/158.", "/155."),
                preset.replace("/158.", "/155."),
            ),
        ] {
            let mut profile = crate::Profile::default();
            profile.preferences.web.user_agent = stored;
            profile.save(&path).unwrap();
            let profile = crate::Profile::load(&path).unwrap().unwrap();
            assert_eq!(profile.preferences.web.user_agent, loaded);
        }
    }

    #[test]
    fn identities_are_checked_before_they_reach_a_header() {
        assert!(
            USER_AGENTS
                .iter()
                .all(|(_, _, agent)| valid_user_agent(agent))
        );
        assert!(!valid_user_agent("Mozilla\r\nCookie: x"));
        assert!(valid_time_zone("America/Argentina/Buenos_Aires"));
        assert!(valid_time_zone("Etc/GMT+3"));
        assert!(!valid_time_zone("Europe/Paris; rm"));
    }

    #[test]
    fn an_older_profile_keeps_the_toolbar_it_had() {
        let preferences: BrowserPreferences = serde_json::from_str("{}").unwrap();
        let toolbar = preferences.toolbar;
        assert!(toolbar.forward && toolbar.extensions && toolbar.shields && toolbar.agent);
        assert!(!toolbar.bookmarks && !toolbar.history && !toolbar.reading_list && !toolbar.share);
    }

    #[test]
    fn the_split_views_button_is_on_unless_a_profile_turned_it_off() {
        let older: BrowserPreferences = serde_json::from_str("{}").unwrap();
        assert!(older.toolbar.split_view);
        let older: BrowserPreferences =
            serde_json::from_str(r#"{"toolbar":{"forward":false}}"#).unwrap();
        assert!(older.toolbar.split_view && !older.toolbar.forward);
        let chosen: BrowserPreferences =
            serde_json::from_str(r#"{"toolbar":{"split_view":false}}"#).unwrap();
        assert!(!chosen.toolbar.split_view);
    }

    #[test]
    fn third_party_cookies_are_blocked_from_the_start_unless_a_profile_chose_otherwise() {
        assert!(WebPreferences::default().block_third_party_cookies);
        let kept: WebPreferences =
            serde_json::from_str(r#"{"block_third_party_cookies":false}"#).unwrap();
        assert!(!kept.block_third_party_cookies);
    }

    #[test]
    fn updates_are_automatic_for_a_profile_that_never_chose_otherwise() {
        let older: BrowserPreferences = serde_json::from_str("{}").unwrap();
        assert!(older.auto_updates());
        // A profile saved when the check was a switch that started off carries the old key,
        // false or not: it says nothing about wanting updates, so it is not read.
        let saved: BrowserPreferences =
            serde_json::from_str(r#"{"auto_check_updates":false}"#).unwrap();
        assert!(saved.auto_updates());
        let chosen: BrowserPreferences = serde_json::from_str(r#"{"updates_off":true}"#).unwrap();
        assert!(!chosen.auto_updates());
    }
}
