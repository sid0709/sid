use serde::{Deserialize, Serialize};
use url::Url;

use super::SiteSearch;
use crate::BrowserPreferences;

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct InactiveSearch {
    pub host: String,
    pub name: String,
    pub description: String,
}

impl InactiveSearch {
    pub fn new(page: &str, description: &str, title: &str) -> Option<Self> {
        let host = host(page)?;
        let description = Url::parse(description).ok()?;
        if !matches!(description.scheme(), "http" | "https")
            || description.host().is_none()
            || !description.username().is_empty()
            || description.password().is_some()
            || description.as_str().len() > 2048
        {
            return None;
        }
        let name: String = title
            .trim()
            .chars()
            .filter(|character| !character.is_control())
            .take(70)
            .collect();
        Some(Self {
            name: if name.is_empty() { host.clone() } else { name },
            host,
            description: description.into(),
        })
    }
}

impl BrowserPreferences {
    pub fn wants_search_discovery(&self, address: &str) -> bool {
        let Some(site) = host(address) else {
            return false;
        };
        !self.dismissed_search_sites.contains(&site)
            && !self
                .inactive_searches
                .iter()
                .any(|entry| entry.host == site)
            && !self.site_searches().iter().any(|entry| {
                entry.keyword == site || host(&entry.template).as_deref() == Some(&site)
            })
    }

    pub fn note_search(&mut self, search: InactiveSearch) -> bool {
        if !self.wants_search_discovery(&search.host) {
            return false;
        }
        self.inactive_searches.insert(0, search);
        self.inactive_searches.truncate(40);
        true
    }

    pub fn dismiss_search(&mut self, site: &str) -> bool {
        let old_count = self.inactive_searches.len();
        self.inactive_searches.retain(|entry| entry.host != site);
        if old_count == self.inactive_searches.len() {
            return false;
        }
        self.dismissed_search_sites.push(site.into());
        if self.dismissed_search_sites.len() > 100 {
            self.dismissed_search_sites.remove(0);
        }
        true
    }

    pub fn activate_search(
        &mut self,
        candidate: &InactiveSearch,
        name: &str,
        template: &str,
    ) -> bool {
        if !self.inactive_searches.contains(candidate) {
            return false;
        }
        let entries = self.site_searches();
        if entries.len() >= 50 {
            return false;
        }
        let base: String = candidate.host.chars().take(36).collect();
        let Some(keyword) = (1..=51)
            .map(|n| {
                if n == 1 {
                    base.clone()
                } else {
                    format!("{base}-{n}")
                }
            })
            .find(|keyword| entries.iter().all(|entry| &entry.keyword != keyword))
        else {
            return false;
        };
        let Some(search) = SiteSearch::new(name, &keyword, template) else {
            return false;
        };
        self.edit_site_searches().push(search);
        self.dismiss_search(&candidate.host)
    }
}

fn host(address: &str) -> Option<String> {
    let address = crate::site_origin(address)?;
    let url = Url::parse(&address).ok()?;
    let host = url.domain()?.trim_end_matches('.');
    let host = host.strip_prefix("www.").unwrap_or(host);
    host.contains('.').then(|| host.to_owned())
}
