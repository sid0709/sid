use std::collections::HashSet;

use browser_core::{NEW_TAB, web_address};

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
            "default-browser-ask" if !self.guest => {
                let Some(ask) = toggle(value) else {
                    return false;
                };
                prefs.default_browser_dismissed = !ask;
            }
            "new-tab-mode" => match value {
                "search" => prefs.new_tab_search = true,
                "start" => prefs.new_tab_search = false,
                _ => return false,
            },
            "start-motion" => {
                let Some((motion, _, _)) = browser_core::StartMotion::OPTIONS
                    .into_iter()
                    .find(|(_, key, _)| *key == value)
                else {
                    return false;
                };
                prefs.start_motion = motion;
            }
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
            "theme-preset" => {
                let Some((_, _, colors)) = crate::pages::settings::theme::PRESETS
                    .iter()
                    .find(|(key, _, _)| *key == value)
                else {
                    return false;
                };
                prefs.theme_tint = if value == "sid" {
                    None
                } else {
                    browser_core::ThemeTint::new(colors.to_vec())
                };
                self.accent = None;
            }
            "theme-tint" => {
                let Ok(colors) = serde_json::from_str(value) else {
                    return false;
                };
                let Some(tint) = browser_core::ThemeTint::new(colors) else {
                    return false;
                };
                prefs.theme_tint = Some(tint);
                self.accent = None;
            }
            "startup-current" if !self.guest && value == "use" => {
                let mut seen = HashSet::new();
                prefs.startup_pages = self
                    .tabs
                    .iter()
                    .filter_map(|(_, address)| web_address(address))
                    .filter(|address| address != NEW_TAB)
                    .filter(|address| seen.insert(address.clone()))
                    .take(30)
                    .collect();
            }
            "download-directory" if value == "default" => prefs.downloads.directory = None,
            "download-auto-open"
                if browser_core::AUTOMATIC_DOWNLOAD_TYPES
                    .iter()
                    .any(|(extension, _)| *extension == value) =>
            {
                prefs.downloads.auto_open_types.insert(value.into());
            }
            "download-auto-clear" if value == "clear" => prefs.downloads.auto_open_types.clear(),
            "preview-images" | "preview-memory" => {
                let Some(enabled) = toggle(value) else {
                    return false;
                };
                if action == "preview-images" {
                    prefs.tab_previews.images = enabled;
                } else {
                    prefs.tab_previews.memory = enabled;
                }
            }
            "search-suggestions" if !self.guest => {
                let Some(enabled) = toggle(value) else {
                    return false;
                };
                prefs.search_suggestions = enabled;
            }
            "auto-check-updates" if !self.guest => {
                let Some(enabled) = toggle(value) else {
                    return false;
                };
                prefs.auto_check_updates = enabled;
            }
            "ask-anywhere" => {
                let Some(keys) = browser_core::AskAnywhere::from_key(value) else {
                    return false;
                };
                prefs.ask_anywhere = keys;
            }
            "hold-to-quit" => {
                let Some(enabled) = toggle(value) else {
                    return false;
                };
                prefs.quit_at_once = !enabled;
            }
            "download-prompt"
            | "download-completion"
            | "shortcut-rows"
            | "warn-on-quit"
            | "start-agent" => {
                let Some(enabled) = toggle(value) else {
                    return false;
                };
                match action {
                    "download-prompt" => prefs.downloads.prompt = enabled,
                    "download-completion" => prefs.downloads.show_on_completion = enabled,
                    "warn-on-quit" => prefs.warn_on_quit = enabled,
                    "start-agent" => prefs.start_agent = enabled,
                    _ => prefs.two_shortcut_rows = enabled,
                }
            }
            _ => return false,
        }
        true
    }
}

#[cfg(test)]
mod tests {
    use browser_core::Profile;

    use crate::pages::PageSnapshot;

    fn snapshot(guest: bool) -> PageSnapshot {
        crate::pages::snapshot(&Profile::default(), false, "", "", guest, true)
    }

    /// The switch pressed: the form it posts holds `value`.
    fn press(snap: &mut PageSnapshot, value: &str) -> bool {
        snap.change_browsing("auto-check-updates", &|name| {
            if name == "value" { value } else { "" }
        })
    }

    #[test]
    fn the_background_update_check_follows_its_switch_and_starts_off() {
        let mut snap = snapshot(false);
        assert!(!snap.preferences.auto_check_updates);
        assert!(press(&mut snap, "on"));
        assert!(snap.preferences.auto_check_updates);
        assert!(press(&mut snap, "off"));
        assert!(!snap.preferences.auto_check_updates);
    }

    #[test]
    fn a_value_that_is_not_on_or_off_changes_nothing() {
        let mut snap = snapshot(false);
        assert!(!press(&mut snap, "maybe"));
        assert!(!snap.preferences.auto_check_updates);
    }

    #[test]
    fn a_guest_window_cannot_turn_it_on() {
        let mut snap = snapshot(true);
        assert!(!press(&mut snap, "on"));
        assert!(!snap.preferences.auto_check_updates);
    }

    #[test]
    fn holding_command_q_to_quit_is_on_until_turned_off() {
        let mut snap = snapshot(false);
        assert!(!snap.preferences.quit_at_once);
        let off = |name: &str| if name == "value" { "off" } else { "" };
        assert!(snap.change_browsing("hold-to-quit", &off));
        assert!(snap.preferences.quit_at_once);
        let on = |name: &str| if name == "value" { "on" } else { "" };
        assert!(snap.change_browsing("hold-to-quit", &on));
        assert!(!snap.preferences.quit_at_once);
    }
}
