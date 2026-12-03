use std::{io, path::Path};

use crate::{
    NEW_TAB, navigation_address,
    session::{load_json, save_json},
    web_address,
};

#[derive(Clone, Debug, serde::Serialize, serde::Deserialize)]
pub struct Link {
    pub title: String,
    pub url: String,
}

impl Link {
    pub fn new(title: impl Into<String>, url: impl Into<String>) -> Self {
        Self {
            title: title.into(),
            url: url.into(),
        }
    }
}

#[derive(Clone, Debug, serde::Serialize, serde::Deserialize)]
pub enum Bookmark {
    Page(Link),
    Folder { title: String, pages: Vec<Link> },
}

#[derive(Clone, Copy, Default, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub enum BookmarkBar {
    #[default]
    Always,
    StartPage,
    Hidden,
}

#[derive(Clone, serde::Serialize, serde::Deserialize)]
#[serde(default)]
pub struct Profile {
    pub bookmarks: Vec<Bookmark>,
    pub history: Vec<Link>,
    pub shortcuts: Vec<Link>,
    pub workspaces: Vec<String>,
    pub horizontal_tabs: bool,
    pub show_full_urls: bool,
    pub hide_tabs: bool,
    pub light: bool,
    pub follow_system_theme: bool,
    pub accent: Option<u32>,
    pub show_home_button: bool,
    pub show_download_button: bool,
    pub agent_panel_left: bool,
    pub bookmark_bar: BookmarkBar,
    pub start_color: usize,
    pub start_clock: bool,
    pub start_greeting: bool,
    pub start_shortcuts: bool,
    pub search_engine: SearchEngine,
    pub restore_session: bool,
    pub site_preferences: SitePreferences,
}

impl Default for Profile {
    fn default() -> Self {
        Self {
            bookmarks: Vec::new(),
            history: Vec::new(),
            shortcuts: Vec::new(),
            workspaces: Vec::new(),
            horizontal_tabs: false,
            show_full_urls: false,
            hide_tabs: false,
            light: false,
            follow_system_theme: false,
            accent: None,
            show_home_button: false,
            show_download_button: false,
            agent_panel_left: false,
            bookmark_bar: BookmarkBar::Always,
            start_color: 1,
            start_clock: true,
            start_greeting: true,
            start_shortcuts: true,
            search_engine: SearchEngine::default(),
            restore_session: true,
            site_preferences: SitePreferences::default(),
        }
    }
}

impl Profile {
    pub fn load(path: &Path) -> io::Result<Option<Self>> {
        load_json(path)
    }

    pub fn save(&self, path: &Path) -> io::Result<()> {
        save_json(self, path)
    }

    pub fn is_bookmarked(&self, url: &str) -> bool {
        self.bookmarks.iter().any(|entry| match entry {
            Bookmark::Page(page) => page.url == url,
            Bookmark::Folder { pages, .. } => pages.iter().any(|page| page.url == url),
        })
    }

    pub fn toggle_bookmark(&mut self, title: &str, url: &str) -> bool {
        let Some(url) = navigation_address(url).filter(|url| url != NEW_TAB) else {
            return false;
        };
        if self.is_bookmarked(&url) {
            self.bookmarks.retain_mut(|entry| match entry {
                Bookmark::Page(page) => page.url != url,
                Bookmark::Folder { pages, .. } => {
                    pages.retain(|page| page.url != url);
                    true
                }
            });
        } else {
            self.bookmarks.push(Bookmark::Page(Link::new(title, url)));
        }
        true
    }

    pub fn record_visit(&mut self, title: &str, url: &str) -> bool {
        let Some(url) = web_address(url).filter(|url| url != NEW_TAB) else {
            return false;
        };
        if self
            .history
            .first()
            .is_some_and(|page| page.url == url && page.title == title)
        {
            return false;
        }
        self.history.retain(|page| page.url != url);
        self.history.insert(0, Link::new(title, url));
        self.history.truncate(200);
        true
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn full_url_preference_defaults_off_and_persists() {
        let mut profile: Profile = serde_json::from_str(r#"{"horizontal_tabs":true}"#).unwrap();
        assert!(!profile.show_full_urls);
        profile.show_full_urls = true;
        let stored: Profile =
            serde_json::from_value(serde_json::to_value(profile).unwrap()).unwrap();
        assert!(stored.show_full_urls);
        assert!(stored.horizontal_tabs);
    }

    #[test]
    fn bookmarks_in_folders_can_be_removed_and_round_trip() {
        let mut profile = Profile {
            bookmarks: vec![Bookmark::Folder {
                title: "Reference".into(),
                pages: vec![Link::new("Example", "https://example.org/")],
            }],
            ..Profile::default()
        };
        assert!(profile.is_bookmarked("https://example.org/"));
        assert!(profile.toggle_bookmark("Example", "https://example.org"));
        assert!(!profile.is_bookmarked("https://example.org/"));
        assert!(profile.toggle_bookmark("Example", "https://example.org"));
        assert!(!profile.toggle_bookmark("Start", NEW_TAB));
        let temp = tempfile::tempdir().unwrap();
        let path = temp.path().join("profile.json");
        profile.save(&path).unwrap();
        assert!(
            Profile::load(&path)
                .unwrap()
                .unwrap()
                .is_bookmarked("https://example.org/")
        );
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub enum SearchEngine {
    #[default]
    Google,
    DuckDuckGo,
    Bing,
    Kagi,
}

impl SearchEngine {
    pub const ALL: [Self; 4] = [Self::Google, Self::DuckDuckGo, Self::Bing, Self::Kagi];

    pub fn key(self) -> &'static str {
        match self {
            Self::Google => "google",
            Self::DuckDuckGo => "duckduckgo",
            Self::Bing => "bing",
            Self::Kagi => "kagi",
        }
    }

    pub fn name(self) -> &'static str {
        match self {
            Self::Google => "Google",
            Self::DuckDuckGo => "DuckDuckGo",
            Self::Bing => "Bing",
            Self::Kagi => "Kagi",
        }
    }

    pub fn endpoint(self) -> &'static str {
        match self {
            Self::Google => "https://www.google.com/search",
            Self::DuckDuckGo => "https://duckduckgo.com/",
            Self::Bing => "https://www.bing.com/search",
            Self::Kagi => "https://kagi.com/search",
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
#[serde(default)]
pub struct SitePreferences {
    pub javascript: bool,
    pub images: bool,
    pub popups: bool,
    pub download_pdf: bool,
    pub rules: std::collections::BTreeMap<String, SiteRule>,
}

impl Default for SitePreferences {
    fn default() -> Self {
        Self {
            javascript: true,
            images: true,
            popups: false,
            download_pdf: false,
            rules: Default::default(),
        }
    }
}

#[derive(Clone, Debug, Default, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
#[serde(default)]
pub struct SiteRule {
    pub javascript: Option<bool>,
    pub images: Option<bool>,
    pub popups: Option<bool>,
}
