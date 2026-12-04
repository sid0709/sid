use browser_core::{SitePermission, SiteRule, site_origin};

use super::{Field, toggle};
use crate::pages::PageSnapshot;

impl PageSnapshot {
    pub(super) fn change_site(&mut self, action: &str, field: Field<'_>) -> bool {
        let value = field("value");
        match action {
            "shields-enabled" => {
                let Some(enabled) = toggle(value) else {
                    return false;
                };
                self.preferences.web.shields.enabled = enabled;
            }
            "shields-allow-site" => {
                let Some(site) = browser_core::shield_host(value) else {
                    return false;
                };
                self.preferences.web.shields.allowed_sites.insert(site);
            }
            "shields-block-site" => {
                self.preferences.web.shields.allowed_sites.remove(value);
            }
            "site-default" => {
                let (Some(kind), Some(allowed)) =
                    (SitePermission::from_key(field("kind")), toggle(value))
                else {
                    return false;
                };
                if allowed {
                    self.site.blocked.remove(&kind);
                } else {
                    self.site.blocked.insert(kind);
                }
            }
            "cookie-exception" => {
                let Some(origin) = site_origin(value) else {
                    return false;
                };
                self.site.cookie_exceptions.insert(origin);
            }
            "cookie-exception-remove" => {
                self.site.cookie_exceptions.remove(value);
            }
            "site-permission" => {
                let Some(origin) = site_origin(value) else {
                    return false;
                };
                let choice = match field("choice") {
                    "allow" => Some(true),
                    "block" => Some(false),
                    "default" => None,
                    _ => return false,
                };
                let rule = self.site.rules.entry(origin.clone()).or_default();
                match field("kind") {
                    "javascript" => rule.javascript = choice,
                    "images" => rule.images = choice,
                    "popups" => rule.popups = choice,
                    key => {
                        let Some(kind) = SitePermission::from_key(key) else {
                            if *rule == SiteRule::default() {
                                self.site.rules.remove(&origin);
                            }
                            return false;
                        };
                        if let Some(allowed) = choice {
                            rule.permissions.insert(kind, allowed);
                        } else {
                            rule.permissions.remove(&kind);
                        }
                    }
                }
                if *rule == SiteRule::default() {
                    self.site.rules.remove(&origin);
                }
            }
            "site-forget" => {
                let Some(origin) = site_origin(value) else {
                    return false;
                };
                self.site.rules.remove(&origin);
                self.site.cookie_exceptions.remove(&origin);
                self.preferences.web.site_zoom.remove(&origin);
            }
            "site-forget-all" if value == "confirm" => {
                self.site.rules.clear();
                self.site.cookie_exceptions.clear();
                self.preferences.web.site_zoom.clear();
            }
            "site-zoom" => {
                let Some(origin) = site_origin(value) else {
                    return false;
                };
                let Ok(zoom @ 25..=500) = field("zoom").parse::<u16>() else {
                    return false;
                };
                self.preferences.web.site_zoom.insert(origin, zoom);
            }
            "site-zoom-remove" => {
                self.preferences.web.site_zoom.remove(value);
            }
            _ => return false,
        }
        true
    }
}
