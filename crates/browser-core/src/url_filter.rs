//! Sites an administrator blocks or allows, written as Chrome's URLBlocklist and URLAllowlist
//! policies write them: `example.com` (the site and its subdomains), `.example.com` (that host
//! only), `https://example.com/path` (a scheme and a path prefix), `example.com:8080`, and `*`
//! (every site). An address an allow pattern matches stays open even when a block pattern
//! matches it too.

/// One pattern of the policy.
#[derive(Clone, Debug, PartialEq, Eq)]
struct Pattern {
    scheme: Option<String>,
    /// Empty for `*`.
    host: String,
    exact_host: bool,
    port: Option<u16>,
    path: String,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct UrlFilter {
    block: Vec<Pattern>,
    allow: Vec<Pattern>,
}

impl UrlFilter {
    pub fn new(block: &[String], allow: &[String]) -> Self {
        Self {
            block: block.iter().filter_map(|text| parse(text)).collect(),
            allow: allow.iter().filter_map(|text| parse(text)).collect(),
        }
    }

    pub fn is_empty(&self) -> bool {
        self.block.is_empty()
    }

    /// Whether the policy keeps a page from opening `address`. Sid's own pages and those that
    /// are not on the web are never blocked.
    pub fn blocks(&self, address: &str) -> bool {
        if self.block.is_empty() {
            return false;
        }
        let Ok(url) = url::Url::parse(address) else {
            return false;
        };
        if !matches!(url.scheme(), "http" | "https" | "ws" | "wss" | "ftp") {
            return false;
        }
        let matching = |patterns: &[Pattern]| patterns.iter().any(|pattern| pattern.matches(&url));
        matching(&self.block) && !matching(&self.allow)
    }
}

impl Pattern {
    fn matches(&self, url: &url::Url) -> bool {
        if self
            .scheme
            .as_deref()
            .is_some_and(|scheme| scheme != url.scheme())
        {
            return false;
        }
        if !self.host.is_empty() {
            let Some(host) = url.host_str() else {
                return false;
            };
            let host = host.to_ascii_lowercase();
            let host = host.trim_end_matches('.');
            let same = host == self.host;
            let below = !self.exact_host
                && host.len() > self.host.len()
                && host.ends_with(&self.host)
                && host.as_bytes()[host.len() - self.host.len() - 1] == b'.';
            if !same && !below {
                return false;
            }
        }
        if self
            .port
            .is_some_and(|port| url.port_or_known_default() != Some(port))
        {
            return false;
        }
        url.path().starts_with(&self.path)
    }
}

fn parse(text: &str) -> Option<Pattern> {
    let text = text.trim();
    if text.is_empty() {
        return None;
    }
    if text == "*" {
        return Some(Pattern {
            scheme: None,
            host: String::new(),
            exact_host: false,
            port: None,
            path: String::new(),
        });
    }
    let (scheme, rest) = match text.split_once("://") {
        Some((scheme, rest)) => (Some(scheme.to_ascii_lowercase()), rest),
        None => (None, text),
    };
    let (authority, path) = match rest.find(['/', '?', '#']) {
        Some(index) => (&rest[..index], &rest[index..]),
        None => (rest, ""),
    };
    let path = path.split(['?', '#']).next().unwrap_or_default();
    let (exact_host, authority) = match authority.strip_prefix('.') {
        Some(host) => (true, host),
        None => (false, authority),
    };
    let (host, port) = match authority.rsplit_once(':') {
        Some((host, port)) if !host.contains(']') || host.ends_with(']') => {
            (host, Some(port.parse::<u16>().ok()?))
        }
        _ => (authority, None),
    };
    let host = host.trim_end_matches('.').to_ascii_lowercase();
    let host = if host == "*" { String::new() } else { host };
    if host.contains(['*', ' ']) {
        return None;
    }
    Some(Pattern {
        scheme,
        host,
        exact_host,
        port,
        path: path.to_owned(),
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn filter(block: &[&str], allow: &[&str]) -> UrlFilter {
        let owned = |list: &[&str]| {
            list.iter()
                .map(|item| (*item).to_owned())
                .collect::<Vec<_>>()
        };
        UrlFilter::new(&owned(block), &owned(allow))
    }

    #[test]
    fn a_site_is_blocked_with_its_subdomains() {
        let rules = filter(&["example.com"], &[]);
        assert!(rules.blocks("https://example.com/"));
        assert!(rules.blocks("http://mail.example.com/inbox"));
        assert!(!rules.blocks("https://notexample.com/"));
        assert!(!rules.blocks("https://example.com.evil.test/"));
        assert!(!rules.blocks("sid://settings"));
    }

    #[test]
    fn a_leading_dot_blocks_only_that_host() {
        let rules = filter(&[".example.com"], &[]);
        assert!(rules.blocks("https://example.com/a"));
        assert!(!rules.blocks("https://www.example.com/a"));
    }

    #[test]
    fn scheme_port_and_path_narrow_a_pattern() {
        let rules = filter(&["https://example.com/private", "example.org:8080"], &[]);
        assert!(rules.blocks("https://example.com/private/report"));
        assert!(!rules.blocks("http://example.com/private"));
        assert!(!rules.blocks("https://example.com/public"));
        assert!(rules.blocks("http://example.org:8080/"));
        assert!(!rules.blocks("http://example.org/"));
    }

    #[test]
    fn the_allow_list_opens_exceptions() {
        let rules = filter(&["*"], &["docs.example.com", "https://example.org/help"]);
        assert!(rules.blocks("https://news.test/"));
        assert!(!rules.blocks("https://docs.example.com/guide"));
        assert!(!rules.blocks("https://example.org/help/faq"));
        assert!(rules.blocks("https://example.org/"));
        assert!(!rules.blocks("file:///tmp/a.html"));
    }

    #[test]
    fn broken_patterns_are_ignored() {
        let rules = filter(&["", "exa*mple.com", "example.com:notaport"], &[]);
        assert!(rules.is_empty());
    }
}
