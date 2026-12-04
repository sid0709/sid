use std::collections::BTreeSet;

use serde::{Deserialize, Serialize};

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct ShieldPreferences {
    pub enabled: bool,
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
