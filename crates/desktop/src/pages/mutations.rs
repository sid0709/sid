use browser_core::{BookmarkBar, Profile, SearchEngine, Theme, site_origin};

use super::State;

impl State {
    pub(super) fn mutate(&mut self, action: &str, form: &str) -> bool {
        if action.starts_with("account-") {
            return self.apply_account_operation(action, form);
        }
        let form: std::collections::HashMap<_, _> =
            url::form_urlencoded::parse(form.as_bytes()).collect();
        let value = form.get("value").map(|value| value.as_ref()).unwrap_or("");
        let enabled = match value {
            "on" => true,
            "off" => false,
            _ => false,
        };
        let toggle = matches!(value, "on" | "off");
        let snap = &mut self.snapshot;
        match action {
            "theme" => {
                let Some(theme) = Theme::from_key(value) else {
                    return false;
                };
                snap.theme = theme;
            }
            "profiles" if value == "open" => self.open_profiles = true,
            "reset" if value == "confirm" => {
                let profile = Profile::default();
                snap.theme = profile.theme;
                snap.accent = profile.accent;
                snap.show_home_button = profile.show_home_button;
                snap.show_download_button = profile.show_download_button;
                snap.agent_panel_left = profile.agent_panel_left;
                snap.search_engine = profile.search_engine;
                snap.restore_session = profile.restore_session;
                snap.site = profile.site_preferences;
                let mut preferences = profile.preferences;
                preferences.agent = std::mem::take(&mut snap.preferences.agent);
                snap.preferences = preferences;
                snap.bookmark_bar = profile.bookmark_bar;
                snap.show_full_urls = profile.show_full_urls;
                snap.horizontal_tabs = profile.horizontal_tabs;
                snap.hide_tabs = profile.hide_tabs;
                snap.start_color = profile.start_color;
                snap.start_clock = profile.start_clock;
                snap.start_greeting = profile.start_greeting;
                snap.start_shortcuts = profile.start_shortcuts;
                #[cfg(target_os = "macos")]
                self.operations
                    .push(super::Operation::SetCaptureExcluded(false));
            }
            "accent" => {
                snap.accent = if value == "sid" {
                    None
                } else {
                    let value = value.strip_prefix('#').unwrap_or(value);
                    if value.len() != 6 {
                        return false;
                    }
                    let Ok(color) = u32::from_str_radix(value, 16) else {
                        return false;
                    };
                    Some(color)
                };
                snap.preferences.theme_tint = None;
            }
            "home-button" if toggle => snap.show_home_button = enabled,
            "toolbar-forward" if toggle => snap.preferences.toolbar.forward = enabled,
            "toolbar-split-view" if toggle => snap.preferences.toolbar.split_view = enabled,
            "toolbar-bookmarks" if toggle => snap.preferences.toolbar.bookmarks = enabled,
            "toolbar-history" if toggle => snap.preferences.toolbar.history = enabled,
            "toolbar-reading-list" if toggle => snap.preferences.toolbar.reading_list = enabled,
            "toolbar-share" if toggle => snap.preferences.toolbar.share = enabled,
            "toolbar-extensions" if toggle => snap.preferences.toolbar.extensions = enabled,
            "toolbar-shields" if toggle => snap.preferences.toolbar.shields = enabled,
            "toolbar-agent" if toggle => snap.preferences.toolbar.agent = enabled,
            "download-button" if toggle => snap.show_download_button = enabled,
            "agent-panel-left" if toggle => snap.agent_panel_left = enabled,
            "full-urls" if toggle => snap.show_full_urls = enabled,
            "horizontal-tabs" if toggle => snap.horizontal_tabs = enabled,
            "hide-tabs" if toggle => snap.hide_tabs = enabled,
            "show-tabs" if toggle => snap.hide_tabs = !enabled,
            "start-clock" if toggle => snap.start_clock = enabled,
            "start-greeting" if toggle => snap.start_greeting = enabled,
            "start-shortcuts" if toggle => snap.start_shortcuts = enabled,
            "agent" if toggle => snap.agent_open = enabled,
            "restore-session" if toggle && !snap.guest => snap.restore_session = enabled,
            "javascript" if toggle && !snap.guest => snap.site.javascript = enabled,
            "images" if toggle && !snap.guest => snap.site.images = enabled,
            "popups" if toggle && !snap.guest => snap.site.popups = enabled,
            "pdf" if toggle => snap.site.download_pdf = enabled,
            "bookmark-bar" => {
                snap.bookmark_bar = match value {
                    "always" => BookmarkBar::Always,
                    "start" => BookmarkBar::StartPage,
                    "hidden" => BookmarkBar::Hidden,
                    _ => return false,
                };
            }
            "search-engine" => {
                if let Some(keyword) = value.strip_prefix("site:") {
                    if !snap
                        .preferences
                        .site_searches()
                        .iter()
                        .any(|entry| entry.keyword == keyword)
                    {
                        return false;
                    }
                    snap.preferences.default_site_search = keyword.into();
                    self.pending = true;
                    return true;
                }
                let Some(engine) = SearchEngine::ALL
                    .into_iter()
                    .find(|engine| engine.key() == value)
                else {
                    return false;
                };
                snap.search_engine = engine;
                snap.preferences.default_site_search.clear();
            }
            "private-search-engine" => {
                snap.preferences.private_search_engine = if value == "same" {
                    None
                } else {
                    let Some(engine) = SearchEngine::ALL
                        .into_iter()
                        .find(|engine| engine.key() == value)
                    else {
                        return false;
                    };
                    Some(engine)
                };
            }
            "clear-history" if value == "confirm" => {
                snap.history.clear();
                self.operations.push(super::Operation::ClearHistory(None));
            }
            "history-text" if toggle && !snap.guest => {
                snap.preferences.history_text.enabled = enabled;
            }
            "history-text-exclude" if !snap.guest && value.len() <= 8192 => {
                snap.preferences.history_text.set_exclusions(value);
            }
            "start-color" => {
                let Ok(color @ 0..=3) = value.parse::<usize>() else {
                    return false;
                };
                snap.start_color = color;
            }
            "site-rule" => {
                let Some(origin) = site_origin(value) else {
                    return false;
                };
                let mut rule = snap.site.rules.get(&origin).cloned().unwrap_or_default();
                let current = browser_core::SiteRule {
                    javascript: choice(form.get("javascript").map(|value| value.as_ref())),
                    images: choice(form.get("images").map(|value| value.as_ref())),
                    popups: choice(form.get("popups").map(|value| value.as_ref())),
                    ..Default::default()
                };
                rule.javascript = current.javascript;
                rule.images = current.images;
                rule.popups = current.popups;
                if rule == browser_core::SiteRule::default() {
                    snap.site.rules.remove(&origin);
                } else {
                    snap.site.rules.insert(origin, rule);
                }
            }
            _ if self.apply_operation(action, &form) => (),
            _ => return false,
        }
        self.pending = true;
        true
    }
}

fn choice(value: Option<&str>) -> Option<bool> {
    match value {
        Some("allow") => Some(true),
        Some("block") => Some(false),
        _ => None,
    }
}
