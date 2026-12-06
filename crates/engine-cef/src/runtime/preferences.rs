mod site;

pub(super) use site::apply_site_preferences;

use browser_core::{DownloadPreferences, SitePreferences, WebPreferences, site_origin};
use cef::{
    CefString, ImplBrowserHost, ImplListValue, ImplPreferenceManager, ImplValue, RequestContext,
    Value, value_create,
};

use super::{
    Engine,
    network::{NO_PREDICTION, PREDICTION},
};
use crate::page::Page;

impl Engine {
    pub fn web_risk(&self) -> Option<crate::threats::WebRisk> {
        self.https.web_risk.clone()
    }

    pub fn set_site_preferences(&mut self, preferences: &SitePreferences) {
        if let Some(context) = self.configured_context() {
            apply_site_preferences(context, &self.site_preferences, preferences, self.guest);
        }
        for (_, context) in self.group.configured_containers() {
            apply_site_preferences(&context, &self.site_preferences, preferences, self.guest);
        }
        self.styles.set_hidden(&preferences.hidden_elements);
        self.site_preferences = preferences.clone();
    }

    pub fn set_web_preferences(&mut self, preferences: &WebPreferences) -> Vec<&'static str> {
        let mut preferences = preferences.clone();
        crate::policy::apply_web(&mut preferences);
        self.styles.focus.store(
            preferences.focus_highlight,
            std::sync::atomic::Ordering::Relaxed,
        );
        let identity_changed = preferences.user_agent != self.web_preferences.user_agent
            || preferences.time_zone != self.web_preferences.time_zone
            || preferences.force_dark != self.web_preferences.force_dark;
        if let Ok(mut agent) = self.user_agent.write() {
            agent.clone_from(&preferences.user_agent);
        }
        if self.guest {
            preferences.block_third_party_cookies = true;
            // Private and guest windows are always looked after.
            preferences.safe_browsing = true;
        }
        if preferences == self.web_preferences {
            return Vec::new();
        }
        let mut rejected = self.configured_context().map_or_else(Vec::new, |context| {
            self.group
                .apply_web_preferences(context, Some(&self.web_preferences), &preferences)
        });
        for (container, context) in self.group.configured_containers() {
            rejected.extend(container.apply_web_preferences(
                &context,
                Some(&self.web_preferences),
                &preferences,
            ));
        }
        self.https
            .only
            .store(preferences.https_only, std::sync::atomic::Ordering::Relaxed);
        self.https.warns.set(preferences.safe_browsing);
        self.web_preferences = preferences;
        for page in self.pages.values() {
            self.apply_zoom(page, &page.address());
        }
        if identity_changed {
            let ids: Vec<_> = self.pages.keys().copied().collect();
            for id in ids {
                self.apply_identity(id);
            }
        }
        rejected
    }

    pub fn set_download_preferences(&self, preferences: &DownloadPreferences) {
        self.downloads.set_preferences(preferences);
    }

    /// The context, once its settings are in place; until then they are only kept here.
    fn configured_context(&self) -> Option<&RequestContext> {
        self.context.as_ref().filter(|_| self.group.configured())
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

/// The value of Chromium's page preloading for a profile's own choice.
pub(super) fn prediction(preferences: &WebPreferences) -> i32 {
    match (preferences.preload_pages, preferences.extended_preload) {
        (true, true) => 3,
        (true, false) => 0,
        (false, _) => NO_PREDICTION,
    }
}

pub(super) fn apply_web_preferences(
    context: &RequestContext,
    previous: Option<&WebPreferences>,
    next: &WebPreferences,
    proxied: bool,
    private: bool,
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
            reset_preference(context, key)
        } else {
            write_preference(context, key, &|value| {
                value.set_string(Some(&CefString::from(next.languages.join(",").as_str())));
            })
        };
        if !updated {
            rejected.push("website languages");
        }
        if next.languages.is_empty() {
            if previous.is_some_and(|old| !old.languages.is_empty()) {
                reset_preference(context, "spellcheck.dictionaries");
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
    // Chromium blocks them in private contexts by itself, and writing this preference
    // through one can change the regular profile it is kept over.
    if !private
        && previous
            .is_none_or(|old| old.block_third_party_cookies != next.block_third_party_cookies)
    {
        let key = "profile.cookie_controls_mode";
        // Not asked to block them, Chromium's own choice stands, not "block nothing".
        let updated = if next.block_third_party_cookies {
            write_preference(context, key, &|value| {
                value.set_int(1);
            })
        } else {
            reset_preference(context, key)
        };
        if !updated {
            rejected.push("third-party cookies");
        }
    }
    if previous.is_none_or(|old| {
        old.preload_pages != next.preload_pages || old.extended_preload != next.extended_preload
    }) {
        let choice = if proxied {
            NO_PREDICTION
        } else {
            prediction(next)
        };
        if !write_preference(context, PREDICTION, &|value| {
            value.set_int(choice);
        }) {
            rejected.push("page preloading");
        }
    }
    // Sid's own engine: the fingerprint protection of the profile (a no-op on stock CEF).
    if !super::identity::apply(context, previous, next, private) {
        rejected.push("fingerprint protection");
    }
    rejected
}

pub(super) fn write_preference(
    context: &RequestContext,
    key: &str,
    write: &dyn Fn(&Value),
) -> bool {
    let key = CefString::from(key);
    if context.can_set_preference(Some(&key)) == 0 {
        return false;
    }
    let Some(mut value) = value_create() else {
        return false;
    };
    write(&value);
    set_preference(context, &key, Some(&mut value))
}

/// Puts a preference back to Chromium's own default.
pub(super) fn reset_preference(context: &RequestContext, key: &str) -> bool {
    let key = CefString::from(key);
    context.can_set_preference(Some(&key)) != 0 && set_preference(context, &key, None)
}

/// The one way to CEF's `SetPreference`; with no value, the preference goes back to its
/// default.
pub(super) fn set_preference(
    store: &impl ImplPreferenceManager,
    key: &CefString,
    value: Option<&mut Value>,
) -> bool {
    // CEF needs somewhere to put its reason: given nowhere, it changes nothing at all.
    let mut reason = CefString::from("");
    store.set_preference(Some(key), value, Some(&mut reason)) != 0
}

impl Engine {
    /// Whether the profile presents another browser or time zone than its own, or has pages
    /// drawn dark: what `apply_identity` sends a new page.
    pub(super) fn has_identity(&self) -> bool {
        !self.web_preferences.user_agent.is_empty()
            || !self.web_preferences.time_zone.is_empty()
            || self.web_preferences.force_dark
            || !self.limits.is_none()
    }

    /// Tells a page the browser and time zone its profile presents, and whether to draw it
    /// dark. Its requests carry the user agent from the request handler too, before this
    /// reaches a new page.
    pub(super) fn apply_identity(&mut self, id: browser_core::TabId) {
        let (agent, zone, dark) = (
            self.web_preferences.user_agent.clone(),
            self.web_preferences.time_zone.clone(),
            self.web_preferences.force_dark,
        );
        let Some(page) = self.pages.get_mut(&id) else {
            return;
        };
        let (reply, _) = std::sync::mpsc::channel();
        if !agent.is_empty() {
            page.agent_request(crate::PageRequest::UserAgent(agent), reply.clone());
        }
        page.agent_request(crate::PageRequest::TimeZone(zone), reply.clone());
        page.agent_request(crate::PageRequest::ForceDark(dark), reply);
        // A page made while the profile is limited is held to it from the start.
        if !self.limits.is_none() {
            self.apply_limits(id);
        }
    }

    /// Holds the pages of this window to the limits of its profile (a slower network and
    /// processor), and lets them go when there are none. Pages made later are held to them as
    /// they are made.
    pub fn set_limits(&mut self, limits: &browser_core::ResourceLimits) {
        if *limits == self.limits {
            return;
        }
        self.limits = *limits;
        let ids: Vec<_> = self.pages.keys().copied().collect();
        for id in ids {
            self.apply_limits(id);
        }
    }

    /// Sends a page the commands that bring it to the current limits, or back to none.
    fn apply_limits(&mut self, id: browser_core::TabId) {
        let commands = crate::automation::limit_commands(&self.limits);
        let Some(page) = self.pages.get_mut(&id) else {
            return;
        };
        let (reply, _) = std::sync::mpsc::channel();
        for command in commands {
            page.agent_request(crate::PageRequest::Limit(command), reply.clone());
        }
    }
}
