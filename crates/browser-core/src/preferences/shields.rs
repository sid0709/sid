use std::collections::BTreeSet;

use serde::{Deserialize, Serialize};

/// The ad and tracker blocker's choices, one set for the whole app.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct ShieldPreferences {
    /// Blocking on every site but those turned off.
    pub enabled: bool,
    /// The sites blocking is off for: hosts without `www.`.
    pub allowed_sites: BTreeSet<String>,
}

impl Default for ShieldPreferences {
    fn default() -> Self {
        Self {
            enabled: true,
            allowed_sites: BTreeSet::new(),
        }
    }
}

impl ShieldPreferences {
    /// Turns blocking on or off for one site.
    pub fn set_blocking(&mut self, site: &str, blocks: bool) {
        if blocks {
            // On again for this site, and for any site above it that would still let it
            // through.
            self.allowed_sites.retain(|allowed| {
                !(site == allowed
                    || site
                        .strip_suffix(allowed.as_str())
                        .is_some_and(|rest| rest.ends_with('.')))
            });
        } else {
            self.allowed_sites.insert(site.to_owned());
        }
    }

    /// Whether blocking does nothing for this address: it was turned off for its site, or
    /// a site above it, or the address is no website.
    pub fn allows(&self, address: &str) -> bool {
        let Some(host) = shield_host(address) else {
            return true;
        };
        if self.allowed_sites.contains(&host) {
            return true;
        }
        host.match_indices('.')
            .any(|(index, _)| self.allowed_sites.contains(&host[index + 1..]))
    }
}

pub fn shield_host(address: &str) -> Option<String> {
    let address = crate::site_origin(address)?;
    let url = url::Url::parse(&address).ok()?;
    let host = url.host_str()?.trim_end_matches('.');
    Some(host.strip_prefix("www.").unwrap_or(host).to_owned())
}

#[cfg(test)]
mod tests {
    use super::ShieldPreferences;

    #[test]
    fn blocking_a_site_again_also_ends_what_a_site_above_it_let_through() {
        let mut rules = ShieldPreferences::default();
        rules.set_blocking("example.org", false);
        rules.set_blocking("other.net", false);
        assert!(rules.allows("https://news.example.org/a"));
        assert!(!rules.allows("https://badexample.org/"));
        rules.set_blocking("news.example.org", true);
        assert!(!rules.allows("https://news.example.org/"));
        assert!(rules.allows("https://www.other.net/"));
    }
}
