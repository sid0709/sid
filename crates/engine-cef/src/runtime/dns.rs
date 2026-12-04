use std::sync::atomic::Ordering;

use browser_core::SecureDns;
use cef::{
    CefString, ImplPreferenceManager, ImplValue, PreferenceManager, preference_manager_get_global,
    value_create,
};

use super::Engine;

const MODE: &str = "dns_over_https.mode";
const TEMPLATES: &str = "dns_over_https.templates";

impl Engine {
    pub fn can_set_secure_dns(&self) -> bool {
        self.runtime.0.ready.load(Ordering::Acquire) && manager().is_some()
    }

    pub fn set_secure_dns(&self, mode: SecureDns) -> Result<(), &'static str> {
        if !self.runtime.0.ready.load(Ordering::Acquire) {
            return Err("Chromium is not ready to change Secure DNS.");
        }
        apply(mode)
    }
}

pub(super) fn apply(option: SecureDns) -> Result<(), &'static str> {
    let prefs =
        manager().ok_or("This Chromium build does not expose writable Secure DNS preferences.")?;
    let mode_key = CefString::from(MODE);
    let url_key = CefString::from(TEMPLATES);
    let (mode, template) = match option {
        SecureDns::System => (None, None),
        SecureDns::Off => (Some("off"), None),
        SecureDns::Automatic => (Some("automatic"), None),
        SecureDns::Cloudflare => (
            Some("secure"),
            Some("https://cloudflare-dns.com/dns-query{?dns}"),
        ),
        SecureDns::Google => (Some("secure"), Some("https://dns.google/dns-query{?dns}")),
        SecureDns::Quad9 => (
            Some("secure"),
            Some("https://dns.quad9.net/dns-query{?dns}"),
        ),
    };
    let mut before = prefs.preference(Some(&url_key));
    if !write(&prefs, &url_key, template) {
        return Err("Chromium rejected the Secure DNS provider.");
    }
    if !write(&prefs, &mode_key, mode) {
        prefs.set_preference(Some(&url_key), before.as_mut(), None);
        return Err("Chromium rejected the Secure DNS mode.");
    }
    Ok(())
}

fn manager() -> Option<PreferenceManager> {
    let manager = preference_manager_get_global()?;
    [MODE, TEMPLATES]
        .into_iter()
        .all(|key| manager.can_set_preference(Some(&CefString::from(key))) != 0)
        .then_some(manager)
}

fn write(manager: &PreferenceManager, key: &CefString, text: Option<&str>) -> bool {
    match text {
        None => manager.set_preference(Some(key), None, None) != 0,
        Some(text) => {
            let Some(mut value) = value_create() else {
                return false;
            };
            value.set_string(Some(&CefString::from(text)));
            manager.set_preference(Some(key), Some(&mut value), None) != 0
        }
    }
}
