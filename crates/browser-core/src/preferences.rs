mod agent;
mod autofill;
mod lasso;
mod performance;
mod runtime;
mod search;
mod site;

use std::{collections::BTreeMap, path::PathBuf};

use serde::{Deserialize, Serialize};

pub use agent::{AgentNote, AgentPreferences, DiaryEntry, RunOutcome};
pub use autofill::AutofillPreferences;
pub use lasso::LassoPreferences;
pub use performance::PerformancePreferences;
pub use runtime::{RuntimePreferences, SecureDns};
pub use search::SiteSearch;
pub use site::{SitePermission, SitePreferences, SiteRule};

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct BrowserPreferences {
    pub home_url: String,
    pub open_startup_pages: bool,
    pub startup_pages: Vec<String>,
    pub new_tab_url: String,
    pub two_shortcut_rows: bool,
    pub downloads: DownloadPreferences,
    pub web: WebPreferences,
    pub site_searches: Vec<SiteSearch>,
    pub default_site_search: String,
    pub agent_model: String,
    pub agent: AgentPreferences,
    pub warn_on_quit: bool,
    pub autofill: AutofillPreferences,
    pub lasso: LassoPreferences,
    pub performance: PerformancePreferences,
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct DownloadPreferences {
    pub directory: Option<PathBuf>,
    pub prompt: bool,
    pub show_on_completion: bool,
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
    pub do_not_track: bool,
    pub https_only: bool,
    pub block_third_party_cookies: bool,
    pub preload_pages: bool,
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
            do_not_track: false,
            https_only: false,
            block_third_party_cookies: false,
            preload_pages: true,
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
