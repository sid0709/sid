use serde::{Deserialize, Serialize};

/// An opt-in, device-local index of visited page text.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct HistoryTextPreferences {
    pub enabled: bool,
    pub excluded_hosts: Vec<String>,
}

impl HistoryTextPreferences {
    pub fn set_exclusions(&mut self, hosts: &str) {
        let mut exclusions: Vec<_> = hosts
            .split([',', ' ', '\n', '\t'])
            .filter_map(crate::shield_host)
            .take(100)
            .collect();
        exclusions.sort_unstable();
        exclusions.dedup();
        self.excluded_hosts = exclusions;
    }

    pub fn excludes(&self, host: &str) -> bool {
        self.excluded_hosts.iter().any(|excluded| {
            host == excluded
                || host
                    .strip_suffix(excluded)
                    .is_some_and(|prefix| prefix.ends_with('.'))
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn full_hosts_and_subdomains_are_excluded() {
        let mut preferences = HistoryTextPreferences::default();
        preferences.set_exclusions("https://EXAMPLE.com/path, accounts.example.org");
        assert!(preferences.excludes("example.com"));
        assert!(preferences.excludes("login.example.com"));
        assert!(preferences.excludes("accounts.example.org"));
        assert!(!preferences.excludes("notexample.com"));
        assert!(!preferences.excludes("example.org"));
    }
}
