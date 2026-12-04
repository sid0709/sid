mod site;

pub(super) use site::apply_site_preferences;

use browser_core::{DownloadPreferences, SitePreferences, WebPreferences, site_origin};
use cef::{
    CefString, ImplBrowserHost, ImplListValue, ImplPreferenceManager, ImplValue, RequestContext,
    Value, value_create,
};

use super::Engine;
use crate::page::Page;

impl Engine {
    pub fn set_site_preferences(&mut self, preferences: &SitePreferences) {
        if let Some(context) = &self.context {
            apply_site_preferences(context, &self.site_preferences, preferences, self.guest);
        }
        self.site_preferences = preferences.clone();
    }

    pub fn set_web_preferences(&mut self, preferences: &WebPreferences) -> Vec<&'static str> {
        if preferences == &self.web_preferences {
            return Vec::new();
        }
        let rejected = self.context.as_ref().map_or_else(Vec::new, |context| {
            apply_web_preferences(context, Some(&self.web_preferences), preferences)
        });
        self.https_only
            .store(preferences.https_only, std::sync::atomic::Ordering::Relaxed);
        if preferences.shields != self.web_preferences.shields {
            *self
                .shields
                .write()
                .unwrap_or_else(|error| error.into_inner()) = preferences.shields.clone();
        }
        self.web_preferences = preferences.clone();
        for page in self.pages.values() {
            self.apply_zoom(page, &page.address());
        }
        rejected
    }

    pub fn set_download_preferences(&self, preferences: &DownloadPreferences) {
        self.downloads.set_preferences(preferences);
    }

    pub(super) fn apply_zoom(&self, page: &Page, address: &str) {
        let Some(origin) = address
            .contains("://")
            .then(|| site_origin(address))
            .flatten()
        else {
            return;
        };
        if let Some(host) = page.host() {
            let zoom = self
                .web_preferences
                .site_zoom
                .get(&origin)
                .copied()
                .unwrap_or(self.web_preferences.zoom);
            let level = (f64::from(zoom.clamp(25, 500)) / 100.0).log(1.2);
            if (host.zoom_level() - level).abs() > 0.001 {
                host.set_zoom_level(level);
            }
        }
    }
}

pub(super) fn apply_web_preferences(
    context: &RequestContext,
    previous: Option<&WebPreferences>,
    next: &WebPreferences,
) -> Vec<&'static str> {
    let mut rejected = Vec::new();
    let mut apply = |label, key, changed, write: &dyn Fn(&Value)| {
        if changed && !write_preference(context, key, write) {
            rejected.push(label);
        }
    };
    for (label, key, before, after) in [
        (
            "caret browsing",
            "settings.a11y.caretbrowsing",
            previous.map(|old| old.caret_browsing),
            next.caret_browsing,
        ),
        (
            "spell check",
            "browser.enable_spellchecking",
            previous.map(|old| old.spellcheck),
            next.spellcheck,
        ),
        (
            "Do Not Track",
            "enable_do_not_track",
            previous.map(|old| old.do_not_track),
            next.do_not_track,
        ),
    ] {
        apply(label, key, before != Some(after), &|value| {
            value.set_bool(i32::from(after));
        });
    }
    if previous.is_none_or(|old| old.languages != next.languages) {
        let key = "intl.accept_languages";
        let updated = if next.languages.is_empty() {
            context.set_preference(Some(&CefString::from(key)), None, None) != 0
        } else {
            write_preference(context, key, &|value| {
                value.set_string(Some(&CefString::from(next.languages.join(",").as_str())));
            })
        };
        if !updated {
            rejected.push("website languages");
        }
        if next.languages.is_empty() {
            let key = CefString::from("spellcheck.dictionaries");
            if previous.is_some_and(|old| !old.languages.is_empty())
                && context.can_set_preference(Some(&key)) != 0
            {
                context.set_preference(Some(&key), None, None);
            }
        } else if let Some(list) = cef::list_value_create() {
            list.set_size(next.languages.len());
            for (index, tag) in next.languages.iter().enumerate() {
                list.set_string(index, Some(&CefString::from(tag.as_str())));
            }
            write_preference(context, "spellcheck.dictionaries", &|value| {
                value.set_list(Some(&mut list.clone()));
            });
        }
    }
    for (label, key, changed, value) in [
        (
            "third-party cookies",
            "profile.cookie_controls_mode",
            previous
                .is_none_or(|old| old.block_third_party_cookies != next.block_third_party_cookies),
            if next.block_third_party_cookies { 1 } else { 0 },
        ),
        (
            "page preloading",
            "net.network_prediction_options",
            previous.is_none_or(|old| {
                old.preload_pages != next.preload_pages
                    || old.extended_preload != next.extended_preload
            }),
            match (next.preload_pages, next.extended_preload) {
                (true, true) => 3,
                (true, false) => 0,
                (false, _) => 2,
            },
        ),
    ] {
        if changed
            && !write_preference(context, key, &|pref| {
                pref.set_int(value);
            })
        {
            rejected.push(label);
        }
    }
    rejected
}

fn write_preference(context: &RequestContext, key: &str, write: &dyn Fn(&Value)) -> bool {
    let key = CefString::from(key);
    if context.can_set_preference(Some(&key)) == 0 {
        return false;
    }
    let Some(mut value) = value_create() else {
        return false;
    };
    write(&value);
    context.set_preference(Some(&key), Some(&mut value), None) != 0
}
