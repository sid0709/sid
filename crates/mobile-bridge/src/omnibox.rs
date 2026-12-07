//! What the address bar does with text and with addresses, on top of browser-core's rules: the
//! same line between an address and a search as desktop, a search that uses the chosen engine,
//! the host an address bar shows, whether a page is secure, and the engine's own suggestions.

use browser_core::{
    NEW_TAB, SearchEngine, clean_link, resolve_address_with_search, search_address, web_address,
};
use url::{Host, Url};

pub(crate) fn engine_by_key(key: &str) -> Option<SearchEngine> {
    SearchEngine::ALL
        .into_iter()
        .find(|engine| engine.key() == key)
}

/// What typed text opens: a web address, a search with the engine, or the start page for
/// nothing. Never one of Sid's own pages, which a phone has none of.
pub(crate) fn resolve(input: &str, engine: SearchEngine) -> String {
    let endpoint = engine.endpoint();
    let resolved = resolve_address_with_search(input, endpoint);
    if web_address(&resolved).is_some() {
        resolved
    } else {
        search_address(endpoint, input.trim())
    }
}

/// The address Chrome-style suggestions fetch for `engine`, or none when the engine has no
/// suggestions to fetch (Kagi's need an account).
pub(crate) fn suggestion_url(engine: SearchEngine, query: &str) -> Option<String> {
    let (endpoint, parameter, extra) = match engine {
        SearchEngine::Google => (
            "https://suggestqueries.google.com/complete/search",
            "q",
            Some(("client", "firefox")),
        ),
        SearchEngine::DuckDuckGo => ("https://duckduckgo.com/ac/", "q", Some(("type", "list"))),
        SearchEngine::Bing => ("https://api.bing.com/osjson.aspx", "query", None),
        SearchEngine::Kagi => return None,
    };
    let mut url = Url::parse(endpoint).ok()?;
    {
        let mut pairs = url.query_pairs_mut();
        pairs.append_pair(parameter, query);
        if let Some((name, value)) = extra {
            pairs.append_pair(name, value);
        }
    }
    Some(url.into())
}

/// Most suggestions that one answer lists.
const MOST_SUGGESTIONS: usize = 5;
/// An answer longer than this is not a list of suggestions.
const LONGEST_ANSWER: usize = 65_536;

#[derive(Clone, Copy, Debug, PartialEq, Eq, uniffi::Enum)]
pub enum MobileSecurity {
    /// The start page, or an address that is no web page.
    None,
    /// Loaded over HTTPS.
    Secure,
    /// Loaded over plain HTTP from another computer.
    NotSecure,
}

/// The host a compact address bar shows: no scheme, path or `www.`. Empty for the start page and
/// for anything that is not a web page.
#[uniffi::export]
pub fn display_host(address: String) -> String {
    let Ok(url) = Url::parse(&address) else {
        return String::new();
    };
    if !matches!(url.scheme(), "http" | "https") {
        return String::new();
    }
    let host = url.host_str().unwrap_or_default().trim_end_matches('.');
    host.strip_prefix("www.").unwrap_or(host).to_owned()
}

/// Whether the address was loaded securely, from the address alone. A platform that also knows
/// of mixed content or a certificate problem shows `NotSecure` for those itself.
#[uniffi::export]
pub fn address_security(address: String) -> MobileSecurity {
    let Ok(url) = Url::parse(&address) else {
        return MobileSecurity::None;
    };
    match url.scheme() {
        "https" => MobileSecurity::Secure,
        "http" if on_this_device(&url) => MobileSecurity::None,
        "http" => MobileSecurity::NotSecure,
        _ => MobileSecurity::None,
    }
}

fn on_this_device(url: &Url) -> bool {
    match url.host() {
        Some(Host::Domain(name)) => {
            name.eq_ignore_ascii_case("localhost") || name.ends_with(".localhost")
        }
        Some(Host::Ipv4(address)) => address.is_loopback(),
        Some(Host::Ipv6(address)) => address.is_loopback(),
        None => false,
    }
}

/// The link to share or copy: the address without the parameters that only say where a link
/// was copied from.
#[uniffi::export]
pub fn shareable_link(address: String) -> String {
    clean_link(&address)
}

/// Whether the address is the start page or a web page that a tab may load.
#[uniffi::export]
pub fn allowed_page_address(address: String) -> bool {
    web_address(&address).is_some()
}

/// Whether the address is a page of the web, and not the start page.
#[uniffi::export]
pub fn is_web_page(address: String) -> bool {
    address != NEW_TAB && web_address(&address).is_some()
}

/// The suggestions in a search engine's answer (an OpenSearch list: the query, then the
/// suggestions). Anything else gives none.
#[uniffi::export]
pub fn parse_search_suggestions(body: String) -> Vec<String> {
    if body.len() > LONGEST_ANSWER {
        return Vec::new();
    }
    let Ok(answer) = serde_json::from_str::<serde_json::Value>(&body) else {
        return Vec::new();
    };
    answer
        .get(1)
        .and_then(serde_json::Value::as_array)
        .into_iter()
        .flatten()
        .filter_map(serde_json::Value::as_str)
        .filter(|item| !item.is_empty() && item.len() <= 300 && !item.chars().any(char::is_control))
        .take(MOST_SUGGESTIONS)
        .map(str::to_owned)
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn text_is_an_address_or_a_search_with_the_chosen_engine() {
        let google = SearchEngine::Google;
        assert_eq!(resolve(" example.org ", google), "https://example.org/");
        assert_eq!(resolve("", google), NEW_TAB);
        assert_eq!(
            resolve("rust & wasm", SearchEngine::DuckDuckGo),
            "https://duckduckgo.com/?q=rust+%26+wasm"
        );
        assert_eq!(
            resolve("서울 날씨", SearchEngine::Bing),
            "https://www.bing.com/search?q=%EC%84%9C%EC%9A%B8+%EB%82%A0%EC%94%A8"
        );
        // Text that no web page opens is searched for, as is a page of Sid's own.
        for input in [
            "javascript:alert(1)",
            "sid://settings",
            "file:///private",
            "about:version",
        ] {
            let address = resolve(input, google);
            assert!(
                address.starts_with("https://www.google.com/search?q="),
                "{input}: {address}"
            );
        }
        // An address with a password in it is not opened.
        assert_eq!(resolve("https://name:secret@example.org", google), NEW_TAB);
        assert_eq!(engine_by_key("kagi"), Some(SearchEngine::Kagi));
        assert_eq!(engine_by_key("nope"), None);
    }

    #[test]
    fn a_compact_address_bar_shows_the_host_only() {
        assert_eq!(
            display_host("https://www.example.com/a/b?c=d".into()),
            "example.com"
        );
        assert_eq!(
            display_host("http://news.example.com:8080/".into()),
            "news.example.com"
        );
        assert_eq!(display_host("https://[::1]:8000/".into()), "[::1]");
        assert_eq!(display_host(NEW_TAB.into()), "");
        assert_eq!(display_host("file:///etc/passwd".into()), "");
        assert_eq!(display_host("not an address".into()), "");
    }

    #[test]
    fn only_a_page_over_plain_http_from_elsewhere_is_marked_not_secure() {
        let security = |address: &str| address_security(address.into());
        assert_eq!(security("https://example.org/"), MobileSecurity::Secure);
        assert_eq!(security("http://example.org/"), MobileSecurity::NotSecure);
        assert_eq!(security("http://203.0.113.9/"), MobileSecurity::NotSecure);
        assert_eq!(security("http://localhost:3000/"), MobileSecurity::None);
        assert_eq!(security("http://127.0.0.1/"), MobileSecurity::None);
        assert_eq!(security(NEW_TAB), MobileSecurity::None);
        assert_eq!(security("data:text/html,hi"), MobileSecurity::None);
    }

    #[test]
    fn shared_links_lose_their_tracking_parameters() {
        assert_eq!(
            shareable_link("https://example.com/a?utm_source=x&id=5".into()),
            "https://example.com/a?id=5"
        );
        assert!(allowed_page_address(NEW_TAB.into()));
        assert!(allowed_page_address("https://example.org".into()));
        assert!(!allowed_page_address("javascript:1".into()));
        assert!(is_web_page("https://example.org/".into()));
        assert!(!is_web_page(NEW_TAB.into()));
    }

    #[test]
    fn suggestions_are_fetched_from_the_engine_and_read_from_its_answer() {
        assert_eq!(
            suggestion_url(SearchEngine::Google, "서울 날씨").unwrap(),
            "https://suggestqueries.google.com/complete/search?q=%EC%84%9C%EC%9A%B8+%EB%82%A0%EC%94%A8&client=firefox"
        );
        assert_eq!(
            suggestion_url(SearchEngine::DuckDuckGo, "rust").unwrap(),
            "https://duckduckgo.com/ac/?q=rust&type=list"
        );
        assert_eq!(
            suggestion_url(SearchEngine::Bing, "rust").unwrap(),
            "https://api.bing.com/osjson.aspx?query=rust"
        );
        assert!(suggestion_url(SearchEngine::Kagi, "rust").is_none());

        let answer =
            r#"["ru",["rust","rustup","","ru\u0007n","rust book","rust lang","rust 2","rust 3"]]"#;
        assert_eq!(
            parse_search_suggestions(answer.into()),
            ["rust", "rustup", "rust book", "rust lang", "rust 2"],
            "empty and control-character entries are left out, and five are kept"
        );
        assert!(parse_search_suggestions("<html>".into()).is_empty());
        assert!(parse_search_suggestions(r#"{"a":1}"#.into()).is_empty());
        assert!(parse_search_suggestions(" ".repeat(70_000)).is_empty());
    }
}
