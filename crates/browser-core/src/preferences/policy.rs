use serde::Deserialize;

use super::{RuntimePreferences, SecureDns};

/// Settings an administrator sets for every profile on this computer. A policy that is set
/// wins over the user's own choice, and the Policy page lists what is in force. The desktop
/// reads the platform's policy source; this type only holds and applies the values.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Deserialize)]
#[serde(default, rename_all = "PascalCase")]
pub struct ManagedPolicy {
    /// `false` turns off private windows.
    pub allow_incognito: Option<bool>,
    pub exclude_from_capture: Option<bool>,
    pub background_apps: Option<bool>,
    pub secure_dns: Option<SecureDns>,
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
        entries
    }
}

fn on_off(value: bool, on: &str, off: &str) -> String {
    if value { on } else { off }.to_string()
}
