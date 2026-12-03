use url::{Host, Url};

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

pub fn resolve_address(input: &str) -> String {
    resolve_address_with_search(input, "https://duckduckgo.com/")
}

pub fn resolve_address_with_search(input: &str, search_endpoint: &str) -> String {
    let input = input.trim();
    if input.is_empty() {
        return NEW_TAB.into();
    }
    if let Some(url) = web_address(input) {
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
    }
}
