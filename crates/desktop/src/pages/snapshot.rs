use browser_core::{
    Bookmark, BookmarkBar, BrowserPreferences, Link, Profile, SearchEngine, SitePreferences, Theme,
};

#[derive(Clone)]
pub(crate) struct PageSnapshot {
    pub(super) theme: Theme,
    pub(super) agent_panel_left: bool,
    pub(super) show_download_button: bool,
    pub(super) show_home_button: bool,
    pub(super) accent: Option<u32>,
    pub(super) guest: bool,
    pub(super) system_light: bool,
    pub(super) search_engine: SearchEngine,
    pub(super) restore_session: bool,
    pub(super) site: SitePreferences,
    pub(super) preferences: BrowserPreferences,
    pub(super) status: Option<(String, bool)>,
    /// The folder of the window's profile, whose diary and Memory Vault the pages read; none in a window that keeps
    /// nothing.
    pub(super) folder: Option<std::path::PathBuf>,
    pub(super) google_pending: bool,
    /// What the last check of the person's sign-ins found, for Settings > Connected Apps
    /// (`sid_harness::connect`); none before the first.
    pub(super) connect_found: Option<std::sync::Arc<sid_harness::connect::Found>>,
    /// What You and the Agent shows, read as a settings page is drawn; none in the search's
    /// index of the rows.
    pub(super) agent: Option<super::agent::AgentView>,
    pub(super) default_browser: Option<bool>,
    pub(super) account: Option<crate::app::account::View>,
    pub(super) web_risk: Option<engine_cef::threats::WebRisk>,
    pub(super) exclude_from_capture: bool,
    pub(super) background_apps: bool,
    /// The language of Sid's menus and bars, as chosen.
    pub(super) ui_language: browser_core::UiLanguage,
    /// Whether media waits for a gesture, from the next launch.
    pub(super) block_autoplay: bool,
    /// The cap on the memory of page scripts in megabytes, from the next launch; zero is none.
    pub(super) js_heap_limit_mb: u32,
    /// How Chromium makes pages, from the next launch: Chrome style runs extensions.
    pub(super) runtime_style: browser_core::RuntimeStyle,
    pub(super) reduce_motion: bool,
    /// The enterprise policy in force, shown on the Policy page and locking the settings it sets.
    pub(super) policy: crate::app::policy::PolicySource,
    pub(super) private_rows: Vec<crate::private_data::Summary>,
    /// The memory vault as its page draws it.
    pub(super) vault: Option<std::sync::Arc<str>>,
    pub(super) energy_saver: Option<engine_cef::EnergySaver>,
    pub(super) secure_dns: Option<browser_core::SecureDns>,
    pub(super) graphics: (bool, bool),
    pub(super) bookmark_bar: BookmarkBar,
    pub(super) show_full_urls: bool,
    pub(super) horizontal_tabs: bool,
    pub(super) hide_tabs: bool,
    pub(super) start_color: usize,
    pub(super) start_clock: bool,
    pub(super) start_greeting: bool,
    pub(super) start_shortcuts: bool,
    pub(super) agent_open: bool,
    pub(super) shields: crate::app::shields::View,
    /// What the profile's blocker stopped, by day; empty in a private window.
    pub(super) shield_report: browser_core::ShieldReport,
    pub(super) profile_name: String,
    pub(super) profile_path: String,
    pub(super) profiles: Vec<browser_core::ProfileIdentity>,
    pub(super) profile_id: Option<u64>,
    pub(super) history: Vec<Visit>,
    pub(super) history_index_bytes: u64,
    pub(super) bookmarks: Vec<(String, String)>,
    /// The bookmarks as they are kept, folders inside folders, for the bookmark manager.
    pub(super) bookmark_tree: Vec<browser_core::Bookmark>,
    pub(super) control: super::ControlView,
    /// What Settings > About says of updates: a newer release that was found, the last check,
    /// and the earlier copy an update kept.
    pub(super) update: crate::update::Notice,
    pub(super) crash_reports: crate::app::crash_reports::View,
    pub(super) aliases: crate::window::AliasView,
    pub(super) ip_protection: crate::app::ip_protection::View,
    pub(super) tabs: Vec<(String, String)>,
    /// What Chromium's task manager lists, as it was read last, for `sid://tasks`; and when.
    pub(super) tasks: Vec<engine_cef::BrowserTask>,
    pub(super) tasks_at: Option<std::time::Instant>,
    /// What was highlighted on pages, for the Highlights page; none in a private window.
    pub(super) annotations: browser_core::Annotations,
    /// The sites the profile opens as apps.
    pub(super) web_apps: Vec<browser_core::WebApp>,
}

impl PageSnapshot {
    pub(super) fn is_light(&self) -> bool {
        self.theme.is_light(self.system_light)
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
        google_pending: false,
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
    pub(super) title: String,
    pub(super) address: String,
    /// When it was last visited, in seconds since 1970; none for an imported page.
    pub(super) at: Option<u64>,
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
