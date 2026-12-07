use serde::Deserialize;

use super::{BrowserPreferences, RuntimePreferences, SecureDns, WebPreferences};
use crate::UrlFilter;

/// Settings an administrator sets for every profile on this computer. A policy that is set
/// wins over the user's own choice, and the Policy page lists what is in force. The desktop
/// reads the platform's policy source; this type only holds and applies the values.
///
/// Names follow Chrome's policies where Chrome has one, so that an administrator's settings
/// carry over: `URLBlocklist`, `URLAllowlist`, `PasswordManagerEnabled`,
/// `AutofillAddressEnabled`, `AutofillCreditCardEnabled`, `BlockThirdPartyCookies`,
/// `DeveloperToolsAvailability` and `HomepageLocation`. `HttpsOnly` and `AiFeaturesEnabled`
/// are Sid's.
#[derive(Clone, Debug, Default, PartialEq, Eq, Deserialize)]
#[serde(default, rename_all = "PascalCase")]
pub struct ManagedPolicy {
    /// `false` turns off private windows.
    pub allow_incognito: Option<bool>,
    pub exclude_from_capture: Option<bool>,
    pub background_apps: Option<bool>,
    pub secure_dns: Option<SecureDns>,
    /// Sites no page may open.
    #[serde(rename = "URLBlocklist")]
    pub url_blocklist: Vec<String>,
    /// Exceptions to the blocklist.
    #[serde(rename = "URLAllowlist")]
    pub url_allowlist: Vec<String>,
    /// `false` turns off saving and filling passwords.
    pub password_manager_enabled: Option<bool>,
    /// `false` turns off filling addresses.
    pub autofill_address_enabled: Option<bool>,
    /// `false` turns off filling cards.
    pub autofill_credit_card_enabled: Option<bool>,
    /// Asks every page for HTTPS first (`true`) or leaves it to the person's choice of none.
    pub https_only: Option<bool>,
    pub block_third_party_cookies: Option<bool>,
    /// `false` turns off every AI feature, as the AI off switch does.
    pub ai_features_enabled: Option<bool>,
    /// Disables accounts, sync, and account-backed services on this computer.
    pub sync_disabled: Option<bool>,
    /// `2` turns off DevTools, as in Chrome.
    pub developer_tools_availability: Option<u8>,
    /// The page Home opens.
    pub homepage_location: Option<String>,
}

impl ManagedPolicy {
    /// Replaces each runtime preference that a policy sets.
    pub fn apply_runtime(&self, preferences: &mut RuntimePreferences) {
        if let Some(exclude) = self.exclude_from_capture {
            preferences.exclude_from_capture = exclude;
        }
        if let Some(background) = self.background_apps {
            preferences.background_apps = background;
        }
        if let Some(dns) = self.secure_dns {
            preferences.secure_dns = dns;
        }
    }

    /// Whether a private window may open.
    pub fn allows_incognito(&self) -> bool {
        self.allow_incognito.unwrap_or(true)
    }

    pub fn allows_sync(&self) -> bool {
        self.sync_disabled != Some(true)
    }

    /// Replaces each profile preference that a policy sets, in the copy of the preferences
    /// that is used. The person's own stored choices stay as they were, so that they return
    /// when the policy goes.
    pub fn apply_profile(&self, preferences: &mut BrowserPreferences) {
        if self.password_manager_enabled == Some(false) {
            preferences.autofill.logins = false;
            preferences.autofill.save_logins = false;
        }
        if self.autofill_address_enabled == Some(false) {
            preferences.autofill.addresses = false;
        }
        if self.autofill_credit_card_enabled == Some(false) {
            preferences.autofill.cards = false;
        }
        self.apply_web(&mut preferences.web);
        if self.ai_features_enabled == Some(false) {
            preferences.ai_off = true;
        }
        if let Some(home) = &self.homepage_location {
            preferences.home_url = home.clone();
        }
    }

    /// Replaces each web setting that a policy sets.
    pub fn apply_web(&self, web: &mut WebPreferences) {
        if let Some(https) = self.https_only {
            web.https_only = https;
        }
        if let Some(block) = self.block_third_party_cookies {
            web.block_third_party_cookies = block;
        }
    }

    /// Whether DevTools may open.
    pub fn allows_devtools(&self) -> bool {
        self.developer_tools_availability != Some(2)
    }

    /// The sites the policy blocks.
    pub fn url_filter(&self) -> UrlFilter {
        UrlFilter::new(&self.url_blocklist, &self.url_allowlist)
    }

    /// The policies that are set, as (name, value) pairs for the Policy page.
    pub fn entries(&self) -> Vec<(&'static str, String)> {
        let mut entries = Vec::new();
        if let Some(allowed) = self.allow_incognito {
            entries.push(("Private windows", on_off(allowed, "Allowed", "Turned off")));
        }
        if let Some(exclude) = self.exclude_from_capture {
            entries.push((
                "Hide windows from screen capture",
                on_off(exclude, "On", "Off"),
            ));
        }
        if let Some(background) = self.background_apps {
            entries.push((
                "Keep running after the last window closes",
                on_off(background, "On", "Off"),
            ));
        }
        if let Some(dns) = self.secure_dns {
            let label = SecureDns::OPTIONS
                .iter()
                .find(|(mode, _, _)| *mode == dns)
                .map_or("", |entry| entry.2);
            entries.push(("Secure DNS", label.to_string()));
        }
        if !self.url_blocklist.is_empty() {
            entries.push(("Blocked sites", self.url_blocklist.join(", ")));
        }
        if !self.url_allowlist.is_empty() {
            entries.push((
                "Sites allowed despite the block",
                self.url_allowlist.join(", "),
            ));
        }
        for (name, value) in [
            (
                "Saving and filling passwords",
                self.password_manager_enabled,
            ),
            ("Filling addresses", self.autofill_address_enabled),
            ("Filling cards", self.autofill_credit_card_enabled),
            ("AI features", self.ai_features_enabled),
            (
                "Account and sync",
                self.sync_disabled.map(|disabled| !disabled),
            ),
        ] {
            if let Some(enabled) = value {
                entries.push((name, on_off(enabled, "Allowed", "Turned off")));
            }
        }
        if let Some(https) = self.https_only {
            entries.push(("Always use HTTPS", on_off(https, "On", "Off")));
        }
        if let Some(block) = self.block_third_party_cookies {
            entries.push(("Block third-party cookies", on_off(block, "On", "Off")));
        }
        if let Some(level) = self.developer_tools_availability {
            entries.push((
                "Developer tools",
                on_off(level != 2, "Allowed", "Turned off"),
            ));
        }
        if let Some(home) = &self.homepage_location {
            entries.push(("Home page", home.clone()));
        }
        entries
    }
}

fn on_off(value: bool, on: &str, off: &str) -> String {
    if value { on } else { off }.to_string()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn an_administrator_can_disable_account_and_sync() {
        let policy: ManagedPolicy = serde_json::from_str(r#"{"SyncDisabled":true}"#).unwrap();
        assert!(!policy.allows_sync());
        assert!(ManagedPolicy::default().allows_sync());
    }

    #[test]
    fn chrome_policy_names_are_read() {
        let policy: ManagedPolicy = serde_json::from_str(
            r#"{"URLBlocklist":["example.com"],"URLAllowlist":["docs.example.com"],
                "PasswordManagerEnabled":false,"AiFeaturesEnabled":false,
                "DeveloperToolsAvailability":2,"HomepageLocation":"https://intranet.test/",
                "HttpsOnly":true,"BlockThirdPartyCookies":true,"AllowIncognito":false}"#,
        )
        .unwrap();
        assert!(policy.url_filter().blocks("https://www.example.com/"));
        assert!(!policy.url_filter().blocks("https://docs.example.com/"));
        assert!(!policy.allows_devtools());
        assert!(!policy.allows_incognito());
        // Private windows, both site lists, passwords, AI, HTTPS, cookies, DevTools, home.
        assert_eq!(policy.entries().len(), 9);
    }

    #[test]
    fn a_policy_overrides_only_what_it_sets() {
        let policy = ManagedPolicy {
            password_manager_enabled: Some(false),
            ai_features_enabled: Some(false),
            https_only: Some(true),
            homepage_location: Some("https://intranet.test/".into()),
            ..ManagedPolicy::default()
        };
        let mut preferences = BrowserPreferences::default();
        preferences.autofill.cards = true;
        policy.apply_profile(&mut preferences);
        assert!(!preferences.autofill.logins && !preferences.autofill.save_logins);
        assert!(preferences.ai_off);
        assert!(preferences.web.https_only);
        assert_eq!(preferences.home_url, "https://intranet.test/");
        assert!(preferences.autofill.cards);
        let mut untouched = BrowserPreferences::default();
        ManagedPolicy::default().apply_profile(&mut untouched);
        assert_eq!(untouched, BrowserPreferences::default());
    }
}
