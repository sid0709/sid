use browser_core::{NEW_TAB, SiteSearch, web_address};

use super::{Field, toggle};
use crate::pages::PageSnapshot;

impl PageSnapshot {
    pub(super) fn change_browsing(&mut self, action: &str, field: Field<'_>) -> bool {
        let value = field("value");
        let prefs = &mut self.preferences;
        match action {
            "home-url" | "new-tab-url" => {
                let address = if value.trim().is_empty() {
                    String::new()
                } else if let Some(address) = web_address(value.trim()).filter(|url| url != NEW_TAB)
                {
                    address
                } else {
                    return false;
                };
                if action == "home-url" {
                    prefs.home_url = address;
                } else {
                    prefs.new_tab_url = address;
                }
            }
            "startup-mode" if !self.guest => match value {
                "start" | "resume" | "pages" => {
                    self.restore_session = value == "resume";
                    prefs.open_startup_pages = value == "pages";
                }
                _ => return false,
            },
            "startup-add" if !self.guest => {
                let Some(address) = web_address(value.trim()).filter(|url| url != NEW_TAB) else {
                    return false;
                };
                if prefs.startup_pages.len() >= 30 {
                    return false;
                }
                if !prefs.startup_pages.contains(&address) {
                    prefs.startup_pages.push(address);
                }
            }
            "startup-remove" if !self.guest => prefs.startup_pages.retain(|url| url != value),
            "startup-current" if !self.guest && value == "use" => {
                prefs.startup_pages = self
                    .tabs
                    .iter()
                    .filter_map(|(_, address)| web_address(address))
                    .filter(|address| address != NEW_TAB)
                    .take(30)
                    .collect();
                prefs.startup_pages.dedup();
            }
            "site-search" => {
                let Some(search) = SiteSearch::new(field("title"), field("keyword"), value) else {
                    return false;
                };
                if let Some(existing) = prefs
                    .site_searches
                    .iter_mut()
                    .find(|entry| entry.keyword == search.keyword)
                {
                    *existing = search;
                } else if prefs.site_searches.len() < 50 {
                    prefs.site_searches.push(search);
                    prefs
                        .site_searches
                        .sort_by(|left, right| left.keyword.cmp(&right.keyword));
                } else {
                    return false;
                }
            }
            "site-search-remove" => {
                prefs.site_searches.retain(|entry| entry.keyword != value);
                if prefs.default_site_search == value {
                    prefs.default_site_search.clear();
                }
            }
            "site-search-default"
                if prefs
                    .site_searches
                    .iter()
                    .any(|entry| entry.keyword == value) =>
            {
                prefs.default_site_search = value.into();
            }
            "site-search-reset" if value == "confirm" => {
                prefs.site_searches.clear();
                prefs.default_site_search.clear();
            }
            "download-directory" if value == "default" => prefs.downloads.directory = None,
            "download-prompt" | "download-completion" | "shortcut-rows" | "warn-on-quit" => {
                let Some(enabled) = toggle(value) else {
                    return false;
                };
                match action {
                    "download-prompt" => prefs.downloads.prompt = enabled,
                    "download-completion" => prefs.downloads.show_on_completion = enabled,
                    "warn-on-quit" => prefs.warn_on_quit = enabled,
                    _ => prefs.two_shortcut_rows = enabled,
                }
            }
            _ => return false,
        }
        true
    }
}
