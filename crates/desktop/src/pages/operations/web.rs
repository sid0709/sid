use super::toggle;
use crate::pages::PageSnapshot;

impl PageSnapshot {
    pub(super) fn change_web(&mut self, action: &str, value: &str) -> bool {
        if action == "fingerprint" {
            return self.change_fingerprint(value);
        }
        if action == "user-agent" {
            let chosen = match value {
                "default" => String::new(),
                "custom" => return true,
                key => match browser_core::USER_AGENTS
                    .iter()
                    .find(|(name, _, _)| *name == key)
                {
                    Some((_, _, agent)) => (*agent).to_owned(),
                    None => return false,
                },
            };
            self.preferences.web.user_agent = chosen;
            return true;
        }
        if action == "user-agent-custom" || action == "time-zone" {
            let value = value.trim();
            let valid = if action == "time-zone" {
                browser_core::valid_time_zone(value)
            } else {
                browser_core::valid_user_agent(value)
            };
            if !valid {
                return false;
            }
            if action == "time-zone" {
                self.preferences.web.time_zone = value.to_owned();
            } else {
                self.preferences.web.user_agent = value.to_owned();
            }
            return true;
        }
        if action == "clear-on-exit" && !self.guest {
            let Some(enabled) = toggle(value) else {
                return false;
            };
            self.preferences.clear_on_exit = enabled;
            return true;
        }
        // Private and guest windows are always warned: the engine turns the choice on there.
        if action == "safe-browsing" && !self.guest {
            let Some(enabled) = toggle(value) else {
                return false;
            };
            self.preferences.web.safe_browsing = enabled;
            return true;
        }
        let web = &mut self.preferences.web;
        match action {
            "zoom" => {
                let Ok(zoom @ 25..=500) = value.parse::<u16>() else {
                    return false;
                };
                web.zoom = zoom;
            }
            "font-size" | "minimum-font-size" => {
                let Ok(size @ 0..=48) = value.parse::<u8>() else {
                    return false;
                };
                if action == "minimum-font-size" {
                    web.minimum_font_size = size;
                } else if size >= 8 {
                    web.font_size = size;
                } else {
                    return false;
                }
            }
            "standard-font" | "serif-font" | "sans-serif-font" | "fixed-font" => {
                let value = value.trim();
                if value.len() > 100 || value.chars().any(char::is_control) {
                    return false;
                }
                let font = match action {
                    "standard-font" => &mut web.standard_font,
                    "serif-font" => &mut web.serif_font,
                    "sans-serif-font" => &mut web.sans_serif_font,
                    _ => &mut web.fixed_font,
                };
                *font = value.into();
            }
            "languages" => {
                let mut languages = Vec::new();
                for language in value
                    .split(',')
                    .map(str::trim)
                    .filter(|language| !language.is_empty())
                {
                    if !valid_language(language) || languages.len() >= 20 {
                        return false;
                    }
                    if !languages
                        .iter()
                        .any(|previous: &String| previous.eq_ignore_ascii_case(language))
                    {
                        languages.push(language.to_owned());
                    }
                }
                web.languages = languages;
            }
            "language-add" if valid_language(value.trim()) && web.languages.len() < 20 => {
                let value = value.trim();
                if !web
                    .languages
                    .iter()
                    .any(|code| code.eq_ignore_ascii_case(value))
                {
                    web.languages.push(value.into());
                }
            }
            "language-remove" => web.languages.retain(|code| code != value),
            "language-earlier" => {
                let Some(index) = web.languages.iter().position(|code| code == value) else {
                    return false;
                };
                if index > 0 {
                    web.languages.swap(index - 1, index);
                }
            }
            "translation-target" => {
                let Some((code, _)) = browser_core::translation_language(value) else {
                    return false;
                };
                web.translation_target = code.into();
            }
            "caret"
            | "spellcheck"
            | "dnt"
            | "third-party-cookies"
            | "preload"
            | "page-translation"
            | "https-only"
            | "lock-private"
            | "force-dark"
            | "focus-highlight" => {
                let Some(enabled) = toggle(value) else {
                    return false;
                };
                match action {
                    "caret" => web.caret_browsing = enabled,
                    "spellcheck" => web.spellcheck = enabled,
                    "page-translation" => web.page_translation = enabled,
                    "dnt" => web.do_not_track = enabled,
                    "https-only" => web.https_only = enabled,
                    "lock-private" => web.lock_private = enabled,
                    "focus-highlight" => web.focus_highlight = enabled,
                    "force-dark" => web.force_dark = enabled,
                    "third-party-cookies" => web.block_third_party_cookies = enabled,
                    _ => web.preload_pages = enabled,
                }
            }
            _ => return false,
        }
        true
    }
}

fn valid_language(tag: &str) -> bool {
    let mut parts = tag.split('-');
    parts.next().is_some_and(|code| {
        (2..=8).contains(&code.len()) && code.bytes().all(|byte| byte.is_ascii_alphabetic())
    }) && parts.all(|part| {
        (1..=8).contains(&part.len()) && part.bytes().all(|byte| byte.is_ascii_alphanumeric())
    })
}

#[cfg(test)]
mod tests {
    use crate::pages::snapshot::snapshot;

    #[test]
    fn the_dangerous_site_warning_switch_changes_the_profiles_choice() {
        let profile = browser_core::Profile::default();
        let mut snap = snapshot(&profile, false, "", "", false, true);
        assert!(snap.preferences.web.safe_browsing);
        assert!(snap.change_web("safe-browsing", "off"));
        assert!(!snap.preferences.web.safe_browsing);
        assert!(snap.change_web("safe-browsing", "on"));
        assert!(snap.preferences.web.safe_browsing);
        assert!(!snap.change_web("safe-browsing", "maybe"));
        // Private and guest windows are always warned: the page cannot turn it off there.
        let mut private = snapshot(&profile, false, "", "", true, true);
        assert!(!private.change_web("safe-browsing", "off"));
        assert!(private.preferences.web.safe_browsing);
    }
}
