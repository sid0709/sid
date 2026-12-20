mod bookmark_html;
pub mod bookmark_tree;
mod changes;
pub mod collections;
mod history;
mod import;
mod reading;
mod theme;
mod transfer;
mod workspaces;

pub use bookmark_html::bookmarks_html;
pub use collections::{Clip, ClipKind};
pub use history::{HISTORY_LIMIT, HistoryFile};
pub use theme::Theme;
pub use transfer::{ImportMode, ProfileSettings, ProfileTransfer, TransferCounts};

use std::{
    io,
    path::Path,
    time::{SystemTime, UNIX_EPOCH},
};

use crate::{
    BrowserPreferences, ClosedRecord, NEW_TAB, SavedGroup, SitePreferences,
    navigation_address,
    session::{load_json, save_bytes},
    web_address,
};

/// What a profile's files hold from its last save, so that the next writes only what changed.
#[derive(Default)]
pub struct ProfileFiles {
    history: HistoryFile,
    settings: Option<Vec<u8>>,
}

#[derive(Clone, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct Link {
    pub title: String,
    pub url: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub visited_at: Option<u64>,
    /// What a collection clipped from the page, when this is an item of one: a text, a picture,
    /// a note. A plain bookmark has none.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub clip: Option<Clip>,
}

impl Link {
    pub fn new(title: impl Into<String>, url: impl Into<String>) -> Self {
        Self {
            title: title.into(),
            url: url.into(),
            visited_at: None,
            clip: None,
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub enum Bookmark {
    Page(Link),
    Folder {
        title: String,
        pages: Vec<Link>,
        /// Folders inside this one, each a `Folder`.
        #[serde(default, skip_serializing_if = "Vec::is_empty")]
        folders: Vec<Bookmark>,
    },
}

#[derive(Clone, Copy, Default, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub enum BookmarkBar {
    #[default]
    Always,
    StartPage,
    Hidden,
}

#[derive(Clone, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
#[serde(default)]
pub struct Profile {
    pub bookmarks: Vec<Bookmark>,
    pub muted_sites: Vec<String>,
    /// Newest first, one entry a page. Kept in `history.jsonl` beside the profile's file, so
    /// it is read from here only in a profile saved before that.
    #[serde(skip_serializing)]
    pub history: Vec<Link>,
    pub reading_list: Vec<Link>,
    pub shortcuts: Vec<Link>,
    /// The workspaces after the built-in Main, which is always there, in order.
    pub workspaces: Vec<String>,
    /// What the person named Main, which is not in `workspaces`. Empty is its own name.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub main_name: String,
    /// The icon of each workspace, Main's first, by its place: an emoji, or the name of one of
    /// Sid's glyphs. An empty one, or none for a place past the list's end, is the default.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub workspace_icons: Vec<String>,
    pub horizontal_tabs: bool,
    pub show_full_urls: bool,
    pub hide_tabs: bool,
    /// The sidebar of vertical tabs shows only its icons, and opens over the page while the
    /// pointer is on it. It is the sidebar's narrow state, apart from `hide_tabs`, which takes
    /// the sidebar away.
    pub collapse_tabs: bool,
    /// While the sidebar is collapsed, resting the pointer on it opens the wide sidebar over the
    /// page (Chrome's "auto expanding tabs"). Off, it opens only from its own button. On by
    /// default, so a profile saved before there was a choice keeps the behavior it has.
    pub auto_expand_tabs: bool,
    pub theme: Theme,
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
    pub preferences: BrowserPreferences,
    /// Tab groups closed with their tabs kept, to be opened again.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub saved_groups: Vec<SavedGroup>,
    /// Tabs and groups closed recently, oldest first, for the Recently Closed list.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub recently_closed: Vec<ClosedRecord>,
    /// Highlights and notes on pages. A private window has none and keeps none.
    #[serde(default, skip_serializing_if = "crate::Annotations::is_empty")]
    pub annotations: crate::Annotations,
    /// Sites the person opens as apps: a window of their own, with no tabs or address bar.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub web_apps: Vec<crate::WebApp>,
}

impl Default for Profile {
    fn default() -> Self {
        Self {
            bookmarks: Vec::new(),
            muted_sites: Vec::new(),
            history: Vec::new(),
            reading_list: Vec::new(),
            shortcuts: Vec::new(),
            workspaces: Vec::new(),
            main_name: String::new(),
            workspace_icons: Vec::new(),
            horizontal_tabs: true,
            show_full_urls: false,
            hide_tabs: false,
            collapse_tabs: false,
            auto_expand_tabs: true,
            theme: Theme::default(),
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
            preferences: BrowserPreferences::default(),
            saved_groups: Vec::new(),
            recently_closed: Vec::new(),
            annotations: crate::Annotations::default(),
            web_apps: Vec::new(),
        }
    }
}

impl Profile {
    pub fn incognito(&self) -> Self {
        let mut profile = Self {
            bookmarks: self.bookmarks.clone(),
            history: self.history.clone(),
            reading_list: self.reading_list.clone(),
            shortcuts: self.shortcuts.clone(),
            horizontal_tabs: self.horizontal_tabs,
            show_full_urls: self.show_full_urls,
            hide_tabs: self.hide_tabs,
            collapse_tabs: self.collapse_tabs,
            auto_expand_tabs: self.auto_expand_tabs,
            show_home_button: self.show_home_button,
            show_download_button: self.show_download_button,
            bookmark_bar: self.bookmark_bar,
            start_color: self.start_color,
            start_clock: self.start_clock,
            start_greeting: self.start_greeting,
            start_shortcuts: self.start_shortcuts,
            search_engine: self
                .preferences
                .private_search_engine
                .unwrap_or(self.search_engine),
            site_preferences: self.site_preferences.clone(),
            ..Self::default()
        };
        profile.preferences.home_url = self.preferences.home_url.clone();
        profile.preferences.web = self.preferences.web.clone();
        profile.preferences.downloads = self.preferences.downloads.clone();
        profile.preferences.start_motion = self.preferences.start_motion;
        profile.preferences.two_shortcut_rows = self.preferences.two_shortcut_rows;
        // A limit on the network or the processor is a test of the profile's pages: a private
        // window is held to it too, or the test would not hold.
        let performance = &self.preferences.performance;
        profile.preferences.performance.network = performance.network;
        profile.preferences.performance.custom_network = performance.custom_network;
        profile.preferences.performance.cpu_slowdown = performance.cpu_slowdown;
        profile.site_preferences.cookie_exceptions.clear();
        for rule in profile.site_preferences.rules.values_mut() {
            rule.permissions.retain(|_, allowed| !*allowed);
        }
        profile.use_private_defaults();
        profile
    }

    pub fn use_private_defaults(&mut self) {
        self.theme = Theme::Dark;
        self.restore_session = false;
        self.preferences.search_suggestions = false;
        self.preferences.history_text = Default::default();
        self.preferences.web.block_third_party_cookies = true;
        // A private window never wears the profile's own fingerprint seed, which would link its
        // pages to the profile; the engine makes it a fresh one for the run.
        self.preferences.web.fingerprint_seed.clear();
    }

    pub fn load(path: &Path) -> io::Result<Option<Self>> {
        let Some(mut profile) =
            load_json::<theme::StoredProfile>(path)?.map(theme::StoredProfile::into_profile)
        else {
            return Ok(None);
        };
        if let Some(history) = history::read(&history::path_for(path))? {
            profile.history = history;
        }
        crate::preferences::update_legacy_user_agent(&mut profile.preferences.web.user_agent);
        profile.preferences.account.follow_moved_server();
        Ok(Some(profile))
    }

    /// Saves the profile, and its history whole beside it.
    pub fn save(&self, path: &Path) -> io::Result<()> {
        self.save_to(path, &mut ProfileFiles::default())
    }

    /// Saves what changed since `files` last saved the profile: a visit adds a line to the
    /// history file and leaves the settings file alone. History goes first, so the settings
    /// are never saved without the history they had.
    pub fn save_to(&self, path: &Path, files: &mut ProfileFiles) -> io::Result<()> {
        files
            .history
            .save(&history::path_for(path), &self.history)?;
        let settings = serde_json::to_vec(self)?;
        if files.settings.as_ref() != Some(&settings) {
            save_bytes(&settings, path)?;
            files.settings = Some(settings);
        }
        Ok(())
    }

    pub fn new_tab_address(&self) -> String {
        web_address(&self.preferences.new_tab_url).unwrap_or_else(|| NEW_TAB.into())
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
        let mut visit = Link::new(title, url);
        visit.visited_at = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .ok()
            .map(|duration| duration.as_secs());
        if self.history.first() == Some(&visit) {
            return false;
        }
        self.history.retain(|page| page.url != visit.url);
        self.history.insert(0, visit);
        self.history.truncate(HISTORY_LIMIT);
        true
    }

    pub fn clear_history(&mut self, since: Option<u64>) {
        self.history.retain(|page| {
            since.is_some_and(|cutoff| page.visited_at.is_none_or(|time| time < cutoff))
        });
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn incognito_reads_the_library_without_inheriting_permissions_or_startup_pages() {
        use crate::SitePermission;

        let address = "https://example.com/";
        let origin = "https://example.com";
        let page = Link::new("Example", address);
        let mut regular = Profile {
            bookmarks: vec![Bookmark::Page(page.clone())],
            shortcuts: vec![page.clone()],
            history: vec![page.clone()],
            reading_list: vec![page],
            theme: Theme::Light,
            ..Profile::default()
        };
        regular.preferences.new_tab_url = address.into();
        regular.preferences.search_suggestions = true;
        regular.search_engine = SearchEngine::Kagi;
        let rule = regular
            .site_preferences
            .rules
            .entry(origin.into())
            .or_default();
        rule.permissions.insert(SitePermission::Camera, true);
        rule.permissions.insert(SitePermission::Microphone, false);
        regular
            .site_preferences
            .cookie_exceptions
            .insert(origin.into());

        let private = regular.incognito();
        assert_eq!(private.bookmarks, regular.bookmarks);
        assert_eq!(private.shortcuts, regular.shortcuts);
        assert_eq!(private.history, regular.history);
        assert_eq!(private.reading_list, regular.reading_list);
        assert_eq!(private.new_tab_address(), NEW_TAB);
        assert!(!private.restore_session && !private.preferences.search_suggestions);
        assert!(private.preferences.web.block_third_party_cookies);
        assert!(private.site_preferences.cookie_exceptions.is_empty());
        let permissions = &private.site_preferences.rules[origin].permissions;
        assert!(!permissions.contains_key(&SitePermission::Camera));
        assert_eq!(permissions.get(&SitePermission::Microphone), Some(&false));
        assert_eq!(private.search_engine, SearchEngine::Kagi);
        regular.preferences.private_search_engine = Some(SearchEngine::DuckDuckGo);
        assert_eq!(regular.incognito().search_engine, SearchEngine::DuckDuckGo);
    }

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
    fn the_sidebar_starts_wide_and_remembers_being_collapsed() {
        // A profile saved before the sidebar could collapse has no such field: it is wide.
        let mut profile: Profile = serde_json::from_str(r#"{"hide_tabs":true}"#).unwrap();
        assert!(!profile.collapse_tabs);
        assert!(profile.hide_tabs, "hiding the sidebar is its own choice");
        profile.collapse_tabs = true;
        let stored: Profile =
            serde_json::from_value(serde_json::to_value(&profile).unwrap()).unwrap();
        assert!(stored.collapse_tabs);
        // A private window starts as the profile left the sidebar.
        assert!(profile.incognito().collapse_tabs);
        // A window commits the change it made, and not one it did not.
        let before = Profile::default();
        let mut edited = before.clone();
        edited.collapse_tabs = true;
        let mut disk = before.clone();
        assert!(disk.apply_changes(&before, &edited));
        assert!(disk.collapse_tabs);
        let mut untouched = before.clone();
        assert!(!untouched.apply_changes(&before, &before));
        assert!(!untouched.collapse_tabs);
    }

    #[test]
    fn a_collapsed_sidebar_opens_on_hover_unless_that_was_turned_off() {
        // A profile saved before the choice existed keeps what it had: the sidebar opens.
        let mut profile: Profile = serde_json::from_str(r#"{"collapse_tabs":true}"#).unwrap();
        assert!(profile.auto_expand_tabs);
        profile.auto_expand_tabs = false;
        let stored: Profile =
            serde_json::from_value(serde_json::to_value(&profile).unwrap()).unwrap();
        assert!(!stored.auto_expand_tabs, "the choice is remembered");
        assert!(!profile.incognito().auto_expand_tabs);
        // A window commits the change it made, and not one it did not.
        let before = Profile::default();
        let mut edited = before.clone();
        edited.auto_expand_tabs = false;
        let mut disk = before.clone();
        assert!(disk.apply_changes(&before, &edited));
        assert!(!disk.auto_expand_tabs);
        let mut untouched = before.clone();
        assert!(!untouched.apply_changes(&before, &before));
        assert!(untouched.auto_expand_tabs);
    }

    #[test]
    fn bookmarks_in_folders_can_be_removed_and_round_trip() {
        let mut profile = Profile {
            bookmarks: vec![Bookmark::Folder {
                title: "Reference".into(),
                pages: vec![Link::new("Example", "https://example.org/")],
                folders: Vec::new(),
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
