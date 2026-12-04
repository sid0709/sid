use serde::{Deserialize, Serialize};

use crate::web_address;

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct SiteSearch {
    pub name: String,
    pub keyword: String,
    pub template: String,
}

impl SiteSearch {
    pub fn new(name: &str, keyword: &str, template: &str) -> Option<Self> {
        let name = name.trim();
        let keyword = keyword.trim().to_ascii_lowercase();
        let template = template.trim();
        let valid_keyword = !keyword.is_empty()
            && keyword.len() <= 40
            && !matches!(keyword.as_str(), "@tabs" | "@bookmarks" | "@history")
            && keyword
                .bytes()
                .all(|byte| byte.is_ascii_alphanumeric() || b"@-._".contains(&byte));
        if name.is_empty() || name.len() > 80 || !valid_keyword || template.len() > 1000 {
            return None;
        }
        let (_, content) = template.split_once("://")?;
        let (authority, suffix) = content.split_at(content.find(['/', '?', '#'])?);
        if authority.contains("%s") || !suffix.split('#').next()?.contains("%s") {
            return None;
        }
        let search = Self {
            name: name.into(),
            keyword,
            template: template.into(),
        };
        search.address("search")?;
        Some(search)
    }

    pub fn address(&self, query: &str) -> Option<String> {
        let query: String = url::form_urlencoded::byte_serialize(query.as_bytes()).collect();
        web_address(&self.template.replace("%s", &query))
    }
}

impl crate::BrowserPreferences {
    pub fn site_searches(&self) -> std::borrow::Cow<'_, [SiteSearch]> {
        if self.site_searches_initialized {
            std::borrow::Cow::Borrowed(&self.site_searches)
        } else {
            let mut searches = self.site_searches.clone();
            for engine in crate::SearchEngine::ALL {
                let Ok(url) = url::Url::parse(engine.endpoint()) else {
                    continue;
                };
                let Some(host) = url.host_str().map(|host| host.trim_start_matches("www.")) else {
                    continue;
                };
                if !searches.iter().any(|search| search.keyword == host)
                    && let Some(search) =
                        SiteSearch::new(engine.name(), host, &format!("{}?q=%s", engine.endpoint()))
                {
                    searches.push(search);
                }
            }
            std::borrow::Cow::Owned(searches)
        }
    }

    pub fn edit_site_searches(&mut self) -> &mut Vec<SiteSearch> {
        if !self.site_searches_initialized {
            self.site_searches = self.site_searches().into_owned();
            self.site_searches_initialized = true;
        }
        &mut self.site_searches
    }
}
mod discovery;

pub use discovery::InactiveSearch;
