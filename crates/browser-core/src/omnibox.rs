use url::{Host, Url};

use crate::internal::{Route, route};

pub const NEW_TAB: &str = "about:blank";

pub fn web_address(input: &str) -> Option<String> {
    if input == NEW_TAB {
        return Some(NEW_TAB.into());
    }
    let url = Url::parse(input).ok()?;
    if matches!(url.scheme(), "http" | "https") && url.has_host() && !has_credentials(&url) {
        Some(url.into())
    } else {
        None
    }
}

pub fn navigation_address(input: &str) -> Option<String> {
    if let Some(target) = route(input) {
        return Some(match target {
            Route::Start => NEW_TAB.into(),
            Route::Redirect(address) => address,
            Route::Page(url) => url.address(),
        });
    }
    web_address(input)
}

pub fn resolve_web_address(input: &str) -> String {
    resolve_input(input, "https://duckduckgo.com/", web_address)
}

pub fn resolve_address(input: &str) -> String {
    resolve_address_with_search(input, "https://duckduckgo.com/")
}

pub fn resolve_address_with_search(input: &str, search_endpoint: &str) -> String {
    resolve_input(input, search_endpoint, navigation_address)
}

fn resolve_input(
    input: &str,
    search_endpoint: &str,
    normalize_address: fn(&str) -> Option<String>,
) -> String {
    let input = input.trim();
    if input.is_empty() {
        return NEW_TAB.into();
    }
    if let Some(url) = normalize_address(input) {
        return url;
    }
    if Url::parse(input).is_ok_and(|url| has_credentials(&url)) {
        return NEW_TAB.into();
    }
    if !input.contains(char::is_whitespace)
        && let Ok(url) = Url::parse(&format!("https://{input}"))
    {
        if url.password().is_some() {
            return NEW_TAB.into();
        }
        let is_address = match url.host() {
            Some(Host::Domain(domain)) => domain == "localhost" || domain.contains('.'),
            Some(Host::Ipv4(_) | Host::Ipv6(_)) => true,
            None => false,
        };
        if is_address && !has_credentials(&url) {
            return url.into();
        }
    }
    search_address(search_endpoint, input)
}

pub fn search_address(search_endpoint: &str, input: &str) -> String {
    let Some(mut search) = web_address(search_endpoint)
        .and_then(|url| Url::parse(&url).ok())
        .filter(Url::has_host)
    else {
        return NEW_TAB.into();
    };
    search.query_pairs_mut().append_pair("q", input);
    search.into()
}

fn has_credentials(url: &Url) -> bool {
    !url.username().is_empty() || url.password().is_some()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn distinguishes_addresses_from_searches() {
        assert_eq!(resolve_address(" example.org "), "https://example.org/");
        assert_eq!(resolve_address("https://[::1]:8000"), "https://[::1]:8000/");
        assert_eq!(resolve_address("localhost:8080"), "https://localhost:8080/");
        assert_eq!(
            resolve_address("rust & wasm"),
            "https://duckduckgo.com/?q=rust+%26+wasm"
        );
        assert!(resolve_address("javascript:alert(1)").starts_with("https://duckduckgo.com/"));
        assert!(web_address("file:///private").is_none());
        assert!(web_address("https://name:secret@example.org").is_none());
        assert_eq!(resolve_address("https://name:secret@example.org"), NEW_TAB);
        assert_eq!(resolve_address("sid://settings"), "sid://settings");
        assert_eq!(
            resolve_address("chrome://extensions"),
            "sid://settings/extensions"
        );
        assert_eq!(resolve_address("about:version"), "sid://settings/help");
        assert_eq!(resolve_address("sid://newtab"), NEW_TAB);
        assert_eq!(resolve_address("chrome://help"), "sid://settings/help");
        assert_eq!(resolve_address("sid://versions"), "sid://settings/help");
        assert_eq!(resolve_address("sid://user:pass@settings"), NEW_TAB);
    }
}
