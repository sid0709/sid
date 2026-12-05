mod agent;
mod agent_settings;
mod autofill;
mod downloads;
mod languages;
mod lasso;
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

pub use agent::{AgentNote, AgentPreferences, AgentViewMode, AnswerDepth, DiaryEntry, RunOutcome};
pub use agent_settings::{AgentSettings, DEFAULT_AGENT_MODEL, model_id};
pub use autofill::AutofillPreferences;
pub use downloads::{AUTOMATIC_DOWNLOAD_TYPES, automatic_download_type};
pub use languages::{TRANSLATION_LANGUAGES, translation_language};
pub use lasso::{LassoHotkey, LassoMode, LassoPreferences, LassoShortcut};
pub use performance::PerformancePreferences;
pub use policy::ManagedPolicy;
pub use runtime::{RuntimePreferences, SecureDns, UiLanguage, remote_debugging_port};
pub use search::{InactiveSearch, SiteSearch};
pub use shields::{ShieldPreferences, shield_host};
pub use site::{SitePermission, SitePreferences, SiteRule};
pub use theme::{ThemeTint, TintColor};

/// The toolbar's optional buttons, besides Home and Downloads, which the profile keeps.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct ToolbarButtons {
    pub forward: bool,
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
    pub home_url: String,
    pub open_startup_pages: bool,
    pub startup_pages: Vec<String>,
    pub new_tab_url: String,
    pub new_tab_search: bool,
    pub start_motion: StartMotion,
    pub two_shortcut_rows: bool,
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
    pub default_browser_dismissed: bool,
    pub autofill: AutofillPreferences,
    pub lasso: LassoPreferences,
    pub performance: PerformancePreferences,
    pub theme_tint: Option<ThemeTint>,
    pub tab_previews: TabPreviewPreferences,
    /// Every AI feature is off for the profile: no agent panel, Full Agent, Lasso, AI tab
    /// grouping or Ask in the address bar, and no call to a model.
    pub ai_off: bool,
    /// Cookies, site data, caches and visit history go when Sid quits.
    pub clear_on_exit: bool,
    pub toolbar: ToolbarButtons,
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
    /// A ring around the element that has the keyboard, on every page.
    pub focus_highlight: bool,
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
            focus_highlight: false,
            lock_private: false,
            block_third_party_cookies: false,
            preload_pages: true,
            extended_preload: false,
        }
    }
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
    fn an_older_profile_keeps_the_toolbar_it_had() {
        let preferences: BrowserPreferences = serde_json::from_str("{}").unwrap();
        let toolbar = preferences.toolbar;
        assert!(toolbar.forward && toolbar.extensions && toolbar.shields && toolbar.agent);
        assert!(!toolbar.bookmarks && !toolbar.history && !toolbar.reading_list && !toolbar.share);
    }
}
