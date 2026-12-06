//! The choices a person makes in Settings: the search engine, the theme, search suggestions, the
//! text size, HTTPS-first, and the sites asked for as a computer's page. Most are fields of
//! browser-core's profile, which desktop shares, so a synced profile carries them across.

use browser_core::{SearchEngine, Theme, site_origin};

use super::MobileLibrary;
use crate::omnibox;

/// Text sizes a person steps through, in percent of the page's own.
pub const TEXT_SIZES: [u32; 11] = [50, 75, 85, 100, 115, 125, 150, 175, 200, 250, 300];

const SMALLEST_TEXT: u32 = 25;
const LARGEST_TEXT: u32 = 500;

#[derive(Clone, Copy, Debug, PartialEq, Eq, uniffi::Enum)]
pub enum MobileTheme {
    System,
    Light,
    Dark,
}

impl From<Theme> for MobileTheme {
    fn from(theme: Theme) -> Self {
        match theme {
            Theme::System => Self::System,
            Theme::Light => Self::Light,
            Theme::Dark => Self::Dark,
        }
    }
}

impl From<MobileTheme> for Theme {
    fn from(theme: MobileTheme) -> Self {
        match theme {
            MobileTheme::System => Self::System,
            MobileTheme::Light => Self::Light,
            MobileTheme::Dark => Self::Dark,
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq, uniffi::Record)]
pub struct MobileSearchEngine {
    /// What `MobileSettings::search_engine` holds.
    pub key: String,
    pub name: String,
    pub endpoint: String,
}

#[derive(Clone, Debug, PartialEq, Eq, uniffi::Record)]
pub struct MobileSettings {
    /// The key of one of `search_engines()`.
    pub search_engine: String,
    pub theme: MobileTheme,
    /// Typed text is sent to the search engine to ask for suggestions. Off until turned on, as
    /// on desktop, and never in a private tab.
    pub search_suggestions: bool,
    /// The text size of pages, in percent.
    pub text_size: u32,
    /// Pages are asked for over HTTPS first; one that does not answer is offered over HTTP.
    pub https_only: bool,
    /// Third-party cookies are refused (Android; iOS always prevents cross-site tracking).
    pub block_third_party_cookies: bool,
}

/// The search engines a person can choose, the same as on desktop.
#[uniffi::export]
pub fn search_engines() -> Vec<MobileSearchEngine> {
    SearchEngine::ALL
        .into_iter()
        .map(|engine| MobileSearchEngine {
            key: engine.key().to_owned(),
            name: engine.name().to_owned(),
            endpoint: engine.endpoint().to_owned(),
        })
        .collect()
}

/// The text sizes to step through.
#[uniffi::export]
pub fn text_sizes() -> Vec<u32> {
    TEXT_SIZES.to_vec()
}

#[uniffi::export]
impl MobileLibrary {
    pub fn settings(&self) -> MobileSettings {
        let state = self.state();
        let profile = &state.profile;
        MobileSettings {
            search_engine: profile.search_engine.key().to_owned(),
            theme: profile.theme.into(),
            search_suggestions: profile.preferences.search_suggestions,
            text_size: u32::from(profile.preferences.web.zoom),
            https_only: profile.preferences.web.https_only,
            block_third_party_cookies: profile.preferences.web.block_third_party_cookies,
        }
    }

    /// Takes the choices in `settings` that are valid and keeps those that changed.
    pub fn update_settings(&self, settings: MobileSettings) {
        self.edit(|profile| {
            let mut changed = false;
            if let Some(engine) = omnibox::engine_by_key(&settings.search_engine)
                && profile.search_engine != engine
            {
                profile.search_engine = engine;
                changed = true;
            }
            let theme = Theme::from(settings.theme);
            changed |= profile.theme != theme;
            profile.theme = theme;
            let preferences = &mut profile.preferences;
            changed |= preferences.search_suggestions != settings.search_suggestions;
            preferences.search_suggestions = settings.search_suggestions;
            let size = settings.text_size.clamp(SMALLEST_TEXT, LARGEST_TEXT);
            let size = u16::try_from(size).unwrap_or(100);
            changed |= preferences.web.zoom != size;
            preferences.web.zoom = size;
            changed |= preferences.web.https_only != settings.https_only;
            preferences.web.https_only = settings.https_only;
            changed |=
                preferences.web.block_third_party_cookies != settings.block_third_party_cookies;
            preferences.web.block_third_party_cookies = settings.block_third_party_cookies;
            ((), changed)
        });
    }

    /// The address that text typed in the address bar opens: a web address, or a search with
    /// the engine (a private tab's own, when one was chosen for private windows).
    pub fn address_for(&self, input: String, private: bool) -> String {
        omnibox::resolve(&input, self.engine(private))
    }

    /// The address to ask the search engine for suggestions at, when suggestions are on and
    /// the text is a search: not in a private tab, not an address, not a `@` command, not too
    /// short or long. The app fetches it and gives the answer to `parse_search_suggestions`.
    pub fn search_suggestion_url(&self, query: String, private: bool) -> Option<String> {
        let query = query.trim();
        let engine = self.engine(private);
        let wanted = !private
            && self.state().profile.preferences.search_suggestions
            && query.chars().count() >= 2
            && query.len() <= 160
            && !query.starts_with('@')
            && !query.chars().any(char::is_control)
            && omnibox::resolve(query, engine)
                == browser_core::search_address(engine.endpoint(), query);
        if wanted {
            omnibox::suggestion_url(engine, query)
        } else {
            None
        }
    }

    /// The text size of a page's site: its own when one was chosen, else the general one.
    pub fn text_size(&self, address: String) -> u32 {
        let state = self.state();
        let web = &state.profile.preferences.web;
        let own = site_origin(&address).and_then(|origin| web.site_zoom.get(&origin).copied());
        u32::from(own.unwrap_or(web.zoom))
    }

    /// Gives the page's site a text size of its own, or takes it back to the general one when
    /// `percent` is the general size.
    pub fn set_site_text_size(&self, address: String, percent: u32) {
        let Some(origin) = site_origin(&address) else {
            return;
        };
        let size = u16::try_from(percent.clamp(SMALLEST_TEXT, LARGEST_TEXT)).unwrap_or(100);
        self.edit(|profile| {
            let web = &mut profile.preferences.web;
            let before = web.site_zoom.get(&origin).copied();
            let after = (size != web.zoom).then_some(size);
            match after {
                Some(size) => {
                    web.site_zoom.insert(origin.clone(), size);
                }
                None => {
                    web.site_zoom.remove(&origin);
                }
            }
            ((), before != after)
        });
    }

    /// Whether the page's site is asked for as a computer's page.
    pub fn uses_desktop_site(&self, address: String) -> bool {
        site_key(&address).is_some_and(|key| self.state().mobile.desktop_sites.contains(&key))
    }

    pub fn set_desktop_site(&self, address: String, desktop: bool) {
        let Some(key) = site_key(&address) else {
            return;
        };
        self.edit_mobile(|mobile| {
            let changed = if desktop {
                mobile.desktop_sites.insert(key)
            } else {
                mobile.desktop_sites.remove(&key)
            };
            ((), changed)
        });
    }
}

impl MobileLibrary {
    fn engine(&self, private: bool) -> SearchEngine {
        let state = self.state();
        let profile = &state.profile;
        if private {
            profile
                .preferences
                .private_search_engine
                .unwrap_or(profile.search_engine)
        } else {
            profile.search_engine
        }
    }
}

/// The host a per-site choice is kept under: no `www.`.
fn site_key(address: &str) -> Option<String> {
    browser_core::shield_host(address)
}

#[cfg(test)]
mod tests {
    use std::path::Path;

    use super::*;

    fn library_in(folder: &Path) -> MobileLibrary {
        MobileLibrary::new(folder.join("library.json").to_string_lossy().into_owned())
    }

    #[test]
    fn a_first_run_starts_with_https_first_and_desktop_defaults() {
        let folder = tempfile::tempdir().unwrap();
        let settings = library_in(folder.path()).settings();
        assert!(settings.https_only);
        assert_eq!(settings.search_engine, "google");
        assert_eq!(settings.theme, MobileTheme::System);
        assert!(
            !settings.search_suggestions,
            "off until turned on, as on desktop"
        );
        assert_eq!(settings.text_size, 100);
        assert!(settings.block_third_party_cookies);
    }

    #[test]
    fn choices_are_kept_across_a_restart_and_invalid_ones_are_ignored() {
        let folder = tempfile::tempdir().unwrap();
        let library = library_in(folder.path());
        let mut settings = library.settings();
        settings.search_engine = "duckduckgo".into();
        settings.theme = MobileTheme::Dark;
        settings.search_suggestions = true;
        settings.text_size = 125;
        settings.https_only = false;
        settings.block_third_party_cookies = false;
        library.update_settings(settings.clone());

        let reopened = library_in(folder.path());
        assert_eq!(reopened.settings(), settings);
        let mut bad = settings.clone();
        bad.search_engine = "no-such-engine".into();
        bad.text_size = 100_000;
        reopened.update_settings(bad);
        let after = reopened.settings();
        assert_eq!(
            after.search_engine, "duckduckgo",
            "an unknown engine changes nothing"
        );
        assert_eq!(after.text_size, 500, "a size is kept within bounds");
        assert_eq!(library_in(folder.path()).settings(), after);
    }

    #[test]
    fn typed_text_opens_a_page_or_a_search_with_the_chosen_engine() {
        let folder = tempfile::tempdir().unwrap();
        let library = library_in(folder.path());
        assert_eq!(
            library.address_for("example.org".into(), false),
            "https://example.org/"
        );
        assert!(
            library
                .address_for("sid browser".into(), false)
                .starts_with("https://www.google.com/search?q=sid+browser")
        );
        let mut settings = library.settings();
        settings.search_engine = "kagi".into();
        library.update_settings(settings);
        assert!(
            library
                .address_for("sid".into(), false)
                .starts_with("https://kagi.com/search?q=sid")
        );
        // A private tab uses the private engine when there is one.
        library.edit(|profile| {
            profile.preferences.private_search_engine = Some(SearchEngine::DuckDuckGo);
            ((), true)
        });
        assert!(
            library
                .address_for("sid".into(), true)
                .starts_with("https://duckduckgo.com/?q=sid")
        );
        assert!(
            library
                .address_for("sid".into(), false)
                .starts_with("https://kagi.com/")
        );
        assert_eq!(
            library.address_for("   ".into(), false),
            browser_core::NEW_TAB
        );
    }

    #[test]
    fn suggestions_are_asked_for_only_when_on_and_only_for_searches() {
        let folder = tempfile::tempdir().unwrap();
        let library = library_in(folder.path());
        assert!(
            library
                .search_suggestion_url("rust".into(), false)
                .is_none(),
            "off"
        );
        let mut settings = library.settings();
        settings.search_suggestions = true;
        library.update_settings(settings.clone());
        assert!(
            library
                .search_suggestion_url("rust lang".into(), false)
                .unwrap()
                .starts_with("https://suggestqueries.google.com/complete/search?q=rust+lang")
        );
        assert!(
            library.search_suggestion_url("rust".into(), true).is_none(),
            "never private"
        );
        for query in [
            "r",
            "example.org",
            "https://example.org/a",
            "@history rust",
            "a\u{7}b",
        ] {
            assert!(
                library.search_suggestion_url(query.into(), false).is_none(),
                "{query}"
            );
        }
        assert!(
            library
                .search_suggestion_url("x".repeat(200), false)
                .is_none()
        );
        settings.search_engine = "kagi".into();
        library.update_settings(settings);
        assert!(
            library
                .search_suggestion_url("rust".into(), false)
                .is_none(),
            "Kagi has none"
        );
    }

    #[test]
    fn a_site_can_have_a_text_size_of_its_own() {
        let folder = tempfile::tempdir().unwrap();
        let library = library_in(folder.path());
        let page = "https://news.example/story";
        assert_eq!(library.text_size(page.into()), 100);
        library.set_site_text_size(page.into(), 150);
        assert_eq!(library.text_size("https://news.example/other".into()), 150);
        assert_eq!(library.text_size("https://other.example/".into()), 100);
        let mut settings = library.settings();
        settings.text_size = 125;
        library.update_settings(settings);
        assert_eq!(library.text_size("https://other.example/".into()), 125);
        assert_eq!(library_in(folder.path()).text_size(page.into()), 150);
        // The general size again takes the site's own away.
        library.set_site_text_size(page.into(), 125);
        assert_eq!(library.text_size(page.into()), 125);
        assert!(library.state().profile.preferences.web.site_zoom.is_empty());
        assert_eq!(TEXT_SIZES.len(), text_sizes().len());
    }

    #[test]
    fn desktop_sites_are_kept_by_host_in_their_own_file() {
        let folder = tempfile::tempdir().unwrap();
        let library = library_in(folder.path());
        assert!(!library.uses_desktop_site("https://www.example.org/a".into()));
        library.set_desktop_site("https://www.example.org/a".into(), true);
        assert!(library.uses_desktop_site("https://example.org/b".into()));
        assert!(!library.uses_desktop_site("https://other.example/".into()));
        assert!(folder.path().join("mobile.json").exists());
        assert!(library_in(folder.path()).uses_desktop_site("https://example.org/".into()));
        library.set_desktop_site("https://example.org/".into(), false);
        assert!(!library_in(folder.path()).uses_desktop_site("https://example.org/".into()));
        library.set_desktop_site("about:blank".into(), true);
    }
}
