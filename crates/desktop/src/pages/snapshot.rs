use browser_core::{
    Bookmark, BookmarkBar, BrowserPreferences, Link, Profile, SearchEngine, SitePreferences, Theme,
};

#[derive(Clone)]
pub(crate) struct PageSnapshot {
    pub(crate) theme: Theme,
    pub(crate) agent_panel_left: bool,
    pub(crate) show_download_button: bool,
    pub(crate) show_home_button: bool,
    pub(crate) accent: Option<u32>,
    pub(crate) guest: bool,
    pub(crate) system_light: bool,
    pub(crate) search_engine: SearchEngine,
    pub(crate) restore_session: bool,
    pub(crate) site: SitePreferences,
    pub(crate) preferences: BrowserPreferences,
    pub(crate) status: Option<(String, bool)>,
    /// The folder of the window's profile, whose diary and Memory Vault the pages read; none in a window that keeps
    /// nothing.
    pub(crate) folder: Option<std::path::PathBuf>,
    /// What the last check of the person's sign-ins found, for Settings > Connected Apps
    /// (`sid_harness::connect`); none before the first.
    pub(crate) connect_found: Option<std::sync::Arc<sid_harness::connect::Found>>,
    /// What You and the Agent shows, read as a settings page is drawn; none in the search's
    /// index of the rows.
    pub(super) agent: Option<super::agent::AgentView>,
    pub(crate) default_browser: Option<bool>,
    pub(crate) account: Option<crate::app::account::View>,
    pub(crate) web_risk: Option<engine_cef::threats::WebRisk>,
    pub(crate) exclude_from_capture: bool,
    pub(crate) background_apps: bool,
    /// The language of Sid's menus and bars, as chosen.
    pub(crate) ui_language: browser_core::UiLanguage,
    /// Whether media waits for a gesture, from the next launch.
    pub(crate) block_autoplay: bool,
    /// The cap on the memory of page scripts in megabytes, from the next launch; zero is none.
    pub(crate) js_heap_limit_mb: u32,
    /// How Chromium makes pages, from the next launch: Chrome style runs extensions.
    pub(crate) runtime_style: browser_core::RuntimeStyle,
    pub(crate) reduce_motion: bool,
    /// The enterprise policy in force, shown on the Policy page and locking the settings it sets.
    pub(crate) policy: crate::app::policy::PolicySource,
    pub(crate) private_rows: Vec<crate::private_data::Summary>,
    /// The memory vault as its page draws it.
    pub(crate) vault: Option<std::sync::Arc<str>>,
    pub(crate) energy_saver: Option<engine_cef::EnergySaver>,
    pub(crate) secure_dns: Option<browser_core::SecureDns>,
    pub(crate) graphics: (bool, bool),
    pub(crate) bookmark_bar: BookmarkBar,
    pub(crate) show_full_urls: bool,
    pub(crate) horizontal_tabs: bool,
    pub(crate) hide_tabs: bool,
    pub(crate) start_color: usize,
    pub(crate) start_clock: bool,
    pub(crate) start_greeting: bool,
    pub(crate) start_shortcuts: bool,
    pub(crate) agent_open: bool,
    pub(crate) shields: crate::app::shields::View,
    /// What the profile's blocker stopped, by day; empty in a private window.
    pub(crate) shield_report: browser_core::ShieldReport,
    pub(crate) profile_name: String,
    pub(crate) profile_path: String,
    pub(crate) profiles: Vec<browser_core::ProfileIdentity>,
    pub(crate) profile_id: Option<u64>,
    pub(super) history: Vec<Visit>,
    pub(crate) history_index_bytes: u64,
    pub(crate) bookmarks: Vec<(String, String)>,
    /// The bookmarks as they are kept, folders inside folders, for the bookmark manager.
    pub(crate) bookmark_tree: Vec<browser_core::Bookmark>,
    pub(crate) control: super::ControlView,
    /// What Settings > About says of updates: a newer release that was found, the last check,
    /// and the earlier copy an update kept.
    pub(crate) update: crate::update::Notice,
    pub(crate) crash_reports: crate::app::crash_reports::View,
    pub(crate) aliases: crate::window::AliasView,
    pub(crate) ip_protection: crate::app::ip_protection::View,
    pub(crate) tabs: Vec<(String, String)>,
    /// What Chromium's task manager lists, as it was read last, for `sid://tasks`; and when.
    pub(crate) tasks: Vec<engine_cef::BrowserTask>,
    pub(crate) tasks_at: Option<std::time::Instant>,
    /// What was highlighted on pages, for the Highlights page; none in a private window.
    pub(crate) annotations: browser_core::Annotations,
    /// The sites the profile opens as apps.
    pub(crate) web_apps: Vec<browser_core::WebApp>,
}

impl PageSnapshot {
    pub(crate) fn is_light(&self) -> bool {
        self.theme.is_light(self.system_light)
    }
}

impl PageSnapshot {
    /// How many pages the profile remembers.
    pub(crate) fn history_len(&self) -> usize {
        self.history.len()
    }

    /// The addresses of the pages the profile remembers.
    pub(crate) fn visited_addresses(&self) -> impl Iterator<Item = &str> {
        self.history.iter().map(|visit| visit.address.as_str())
    }

    /// The pages the profile remembers, the latest first: each one's title, address, and when it
    /// was last visited (seconds since 1970; none for an imported page).
    pub(crate) fn visits(&self) -> impl Iterator<Item = (&str, &str, Option<u64>)> {
        self.history
            .iter()
            .map(|visit| (visit.title.as_str(), visit.address.as_str(), visit.at))
    }
}

pub(super) fn snapshot(
    profile: &Profile,
    agent_open: bool,
    name: &str,
    path: &str,
    guest: bool,
    system_light: bool,
) -> PageSnapshot {
    PageSnapshot {
        theme: profile.theme,
        agent_panel_left: profile.agent_panel_left,
        show_download_button: profile.show_download_button,
        show_home_button: profile.show_home_button,
        accent: profile.accent,
        guest,
        system_light,
        search_engine: profile.search_engine,
        restore_session: profile.restore_session,
        site: profile.site_preferences.clone(),
        preferences: profile.preferences.clone(),
        status: None,
        folder: None,
        connect_found: None,
        agent: None,
        default_browser: None,
        account: None,
        web_risk: None,
        exclude_from_capture: false,
        background_apps: false,
        ui_language: browser_core::UiLanguage::System,
        block_autoplay: false,
        js_heap_limit_mb: 0,
        runtime_style: browser_core::RuntimeStyle::Chrome,
        reduce_motion: false,
        policy: Default::default(),
        private_rows: Vec::new(),
        vault: None,
        energy_saver: None,
        secure_dns: None,
        graphics: (true, false),
        bookmark_bar: profile.bookmark_bar,
        show_full_urls: profile.show_full_urls,
        horizontal_tabs: profile.horizontal_tabs,
        hide_tabs: profile.hide_tabs,
        start_color: profile.start_color,
        start_clock: profile.start_clock,
        start_greeting: profile.start_greeting,
        start_shortcuts: profile.start_shortcuts,
        agent_open,
        shields: Default::default(),
        shield_report: Default::default(),
        profile_name: name.into(),
        profile_path: path.into(),
        profiles: Vec::new(),
        profile_id: None,
        history: visits(&profile.history),
        history_index_bytes: 0,
        bookmarks: bookmark_pairs(&profile.bookmarks),
        bookmark_tree: profile.bookmarks.clone(),
        control: Default::default(),
        update: Default::default(),
        crash_reports: Default::default(),
        aliases: Default::default(),
        ip_protection: Default::default(),
        tabs: Vec::new(),
        tasks: Vec::new(),
        tasks_at: None,
        annotations: profile.annotations.clone(),
        web_apps: profile.web_apps.clone(),
    }
}

/// A page in history, for the history page.
#[derive(Clone)]
pub(super) struct Visit {
    pub(crate) title: String,
    pub(crate) address: String,
    /// When it was last visited, in seconds since 1970; none for an imported page.
    pub(crate) at: Option<u64>,
}

fn visits(links: &[Link]) -> Vec<Visit> {
    links
        .iter()
        .map(|link| Visit {
            title: link.title.clone(),
            address: link.url.clone(),
            at: link.visited_at,
        })
        .collect()
}

fn bookmark_pairs(bookmarks: &[Bookmark]) -> Vec<(String, String)> {
    fn walk(entries: &[Bookmark], name: &str, pairs: &mut Vec<(String, String)>) {
        for entry in entries {
            match entry {
                Bookmark::Page(link) if name.is_empty() => {
                    pairs.push((link.title.clone(), link.url.clone()))
                }
                Bookmark::Page(link) => {
                    pairs.push((format!("{name} / {}", link.title), link.url.clone()))
                }
                Bookmark::Folder {
                    title,
                    pages,
                    folders,
                } => {
                    let full = if name.is_empty() {
                        title.clone()
                    } else {
                        format!("{name} / {title}")
                    };
                    for page in pages {
                        pairs.push((format!("{full} / {}", page.title), page.url.clone()));
                    }
                    walk(folders, &full, pairs);
                }
            }
        }
    }
    let mut pairs = Vec::new();
    walk(bookmarks, "", &mut pairs);
    pairs
}
