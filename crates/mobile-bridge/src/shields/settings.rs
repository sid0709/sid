//! The blocker's switches: on or off for the app and for a site.

use super::*;

#[uniffi::export]
impl MobileShields {
    /// The blocker's choices and lists live in `folder`.
    #[uniffi::constructor]
    pub fn new(folder: String) -> Self {
        let folder = PathBuf::from(folder);
        let saved = files::load_json(&folder.join("shields.json"));
        Self {
            folder,
            saved: Mutex::new(saved),
            engine: RwLock::new(None),
        }
    }

    /// Blocking is on for the app (a site can still be let through).
    pub fn enabled(&self) -> bool {
        self.saved().rules.enabled
    }

    pub fn set_enabled(&self, enabled: bool) {
        let mut saved = self.saved();
        if saved.rules.enabled != enabled {
            saved.rules.enabled = enabled;
            self.keep(&saved);
        }
    }

    /// Whether blocking works for the page at this address: on, and not turned off for its
    /// site or a site above it. A page that is not on the web is never blocked.
    pub fn blocking_for(&self, address: String) -> bool {
        let saved = self.saved();
        saved.rules.enabled && !saved.rules.allows(&address)
    }

    /// Turns blocking on or off for the page's site.
    pub fn set_site_blocking(&self, address: String, blocks: bool) {
        let Some(host) = browser_core::shield_host(&address) else {
            return;
        };
        let mut saved = self.saved();
        let before = saved.rules.clone();
        saved.rules.set_blocking(&host, blocks);
        if saved.rules != before {
            self.keep(&saved);
        }
    }

    /// The sites blocking is turned off for.
    pub fn allowed_sites(&self) -> Vec<String> {
        self.saved().rules.allowed_sites.iter().cloned().collect()
    }
}
