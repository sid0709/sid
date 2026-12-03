//! Tab history and address-bar suggestions.
//!
//! These functions do not touch GPUI or Chromium. The window uses them so the
//! navigation behaviour can be tested without a GPU.

/// Pages offered by the address-bar overlay. They are labels for the synthetic
/// content plane. This build does not load them in Chromium.
pub const KNOWN_PAGES: &[&str] = &[
    "https://example.com",
    "https://example.com/docs",
    "https://news.ycombinator.com",
    "https://www.wikipedia.org",
    "https://github.com/zed-industries/zed",
    "about:integration",
];

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Tab {
    pub title: String,
    pub url: String,
    pub back: Vec<String>,
    pub forward: Vec<String>,
}

impl Tab {
    pub fn new(url: impl Into<String>) -> Self {
        let url = normalize_url(url.into());
        Self {
            title: title_for(&url),
            url,
            back: Vec::new(),
            forward: Vec::new(),
        }
    }

    pub fn navigate(&mut self, raw: impl Into<String>) {
        let next = normalize_url(raw.into());
        if next == self.url {
            return;
        }
        self.back.push(self.url.clone());
        self.forward.clear();
        self.url = next;
        self.title = title_for(&self.url);
    }

    pub fn go_back(&mut self) -> bool {
        let Some(previous) = self.back.pop() else {
            return false;
        };
        self.forward.push(self.url.clone());
        self.url = previous;
        self.title = title_for(&self.url);
        true
    }

    pub fn go_forward(&mut self) -> bool {
        let Some(next) = self.forward.pop() else {
            return false;
        };
        self.back.push(self.url.clone());
        self.url = next;
        self.title = title_for(&self.url);
        true
    }

    pub fn can_go_back(&self) -> bool {
        !self.back.is_empty()
    }

    pub fn can_go_forward(&self) -> bool {
        !self.forward.is_empty()
    }
}

/// Turn whatever the user typed into a URL string the chrome can store.
pub fn normalize_url(raw: String) -> String {
    let trimmed = raw.trim();
    if trimmed.is_empty() {
        return "about:blank".to_string();
    }
    if trimmed.starts_with("about:")
        || trimmed.starts_with("https://")
        || trimmed.starts_with("http://")
    {
        return trimmed.to_string();
    }
    if trimmed.contains(' ') || !trimmed.contains('.') {
        let query = trimmed.replace(' ', "+");
        return format!("https://duckduckgo.com/?q={query}");
    }
    format!("https://{trimmed}")
}

pub fn title_for(url: &str) -> String {
    url.trim_start_matches("https://")
        .trim_start_matches("http://")
        .trim_end_matches('/')
        .chars()
        .take(28)
        .collect()
}

/// Case-insensitive substring match against [`KNOWN_PAGES`].
pub fn suggestions(query: &str) -> Vec<&'static str> {
    let needle = query.trim().to_ascii_lowercase();
    if needle.is_empty() {
        return Vec::new();
    }
    KNOWN_PAGES
        .iter()
        .copied()
        .filter(|page| page.to_ascii_lowercase().contains(&needle))
        .take(6)
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn history_round_trip() {
        let mut tab = Tab::new("https://example.com");
        assert!(!tab.can_go_back());
        tab.navigate("wikipedia.org");
        assert_eq!(tab.url, "https://wikipedia.org");
        assert!(tab.go_back());
        assert_eq!(tab.url, "https://example.com");
        assert!(tab.can_go_forward());
        assert!(tab.go_forward());
        assert_eq!(tab.url, "https://wikipedia.org");
        tab.navigate("https://example.com");
        assert!(!tab.can_go_forward());
    }

    #[test]
    fn suggestions_match_a_substring() {
        let found = suggestions("WIKI");
        assert_eq!(found, vec!["https://www.wikipedia.org"]);
        assert!(suggestions("   ").is_empty());
    }

    #[test]
    fn words_become_a_search() {
        assert_eq!(
            normalize_url("  gpui cef  ".to_string()),
            "https://duckduckgo.com/?q=gpui+cef"
        );
    }
}
