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
        let (base, query) = template.split_once('?')?;
        if base.contains("%s") || !query.split('#').next()?.contains("%s") {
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
