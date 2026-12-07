mod settings_routes;

use url::Url;

/// A built-in `sid://` page, grouped the way Chrome groups `chrome://` pages.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct BuiltinPage {
    pub host: &'static str,
    pub title: &'static str,
    pub summary: &'static str,
    pub group: BuiltinGroup,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum BuiltinGroup {
    Everyday,
    Diagnostics,
    Internal,
    Removed,
    Command,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct InternalUrl {
    pub host: String,
    pub path: String,
    pub query: String,
    pub fragment: String,
}

impl InternalUrl {
    pub fn address(&self) -> String {
        let mut out = format!("sid://{}", self.host);
        if !self.path.is_empty() {
            out.push('/');
            out.push_str(&self.path);
        }
        if !self.query.is_empty() {
            out.push('?');
            out.push_str(&self.query);
        }
        if !self.fragment.is_empty() {
            out.push('#');
            out.push_str(&self.fragment);
        }
        out
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Route {
    Start,
    Redirect(String),
    Page(InternalUrl),
}

pub fn route(input: &str) -> Option<Route> {
    let loose = parse(input)?;
    let url = alias(loose.clone());
    if url.host == "newtab" {
        return Some(Route::Start);
    }
    if loose.host != url.host || loose.path != url.path {
        return Some(Route::Redirect(url.address()));
    }
    Some(Route::Page(url))
}

pub fn builtin_pages() -> &'static [BuiltinPage] {
    &PAGES
}

pub const CHROMIUM_EMBEDDED_PAGES: &[&str] = &[
    "ai-overlay-dialog",
    "compose",
    "data-sharing",
    "drive-picker-host",
    "glic",
    "lens",
    "lens-overlay",
    "ntp-microsoft-auth",
    "print",
    "read-anything-side-panel.top-chrome",
];

fn parse(input: &str) -> Option<InternalUrl> {
    let input = input.trim();
    if input
        .split(['/', '?', '#'])
        .any(|segment| segment == ".." || segment == ".")
    {
        return None;
    }
    let rewritten = as_sid_url(input)?;
    let url = Url::parse(&rewritten).ok()?;
    if url.scheme() != "sid"
        || !url.username().is_empty()
        || url.password().is_some()
        || url.port().is_some()
    {
        return None;
    }
    let host = url.host_str()?.to_ascii_lowercase();
    if !valid_host(&host) {
        return None;
    }
    let path = url
        .path()
        .split('/')
        .filter(|segment| !segment.is_empty())
        .collect::<Vec<_>>()
        .join("/");
    if !path.is_empty() && !valid_path(&path) {
        return None;
    }
    let query = url.query().unwrap_or("");
    // The warning page about a dangerous site carries the address it stands for.
    let limit = if host == "warning" {
        crate::threats::WARNING_QUERY_LIMIT
    } else {
        200
    };
    if query.len() > limit
        || query
            .bytes()
            .any(|byte| byte.is_ascii_whitespace() || byte < 0x20)
    {
        return None;
    }
    Some(InternalUrl {
        host,
        path,
        query: query.to_string(),
        fragment: url.fragment().unwrap_or("").chars().take(200).collect(),
    })
}

fn as_sid_url(input: &str) -> Option<String> {
    let (scheme, rest) = input.split_once(':')?;
    if !scheme
        .bytes()
        .all(|byte| byte.is_ascii_alphabetic() || byte == b'-')
    {
        return None;
    }
    let rest = rest.trim();
    match scheme.to_ascii_lowercase().as_str() {
        "sid" | "chrome" => {
            let rest = rest.trim_start_matches('/');
            let host = rest.split(['/', '?', '#']).next().unwrap_or(rest);
            if host.is_empty() || host.contains('@') {
                return None;
            }
            Some(format!("sid://{rest}"))
        }
        "chrome-untrusted" => Some(format!("sid://untrusted/{}", rest.trim_start_matches('/'))),
        "about" => {
            let name = rest.split(['/', '?', '#']).next().unwrap_or(rest);
            if name.is_empty()
                || name.eq_ignore_ascii_case("blank")
                || name.eq_ignore_ascii_case("srcdoc")
            {
                return None;
            }
            Some(format!("sid://{rest}"))
        }
        _ => None,
    }
}

fn alias(mut url: InternalUrl) -> InternalUrl {
    if url.host == "new-tab-page" {
        url.host = "newtab".into();
    } else if let Some(path) = settings_routes::path(&url.host, &url.path) {
        url.host = "settings".into();
        url.path = path;
    }
    url
}

fn valid_host(host: &str) -> bool {
    !host.is_empty()
        && host.len() <= 80
        && host.split('.').all(|label| {
            !label.is_empty()
                && !label.starts_with('-')
                && !label.ends_with('-')
                && label
                    .bytes()
                    .all(|byte| byte.is_ascii_alphanumeric() || byte == b'-')
        })
}

fn valid_path(path: &str) -> bool {
    path.len() <= 300
        && path.split('/').all(|segment| {
            !segment.is_empty()
                && segment != "."
                && segment != ".."
                && segment
                    .bytes()
                    .all(|byte| byte.is_ascii_alphanumeric() || matches!(byte, b'-' | b'_' | b'.'))
        })
}

macro_rules! page {
    ($group:ident, $host:literal, $title:literal, $summary:literal) => {
        BuiltinPage {
            host: $host,
            title: $title,
            summary: $summary,
            group: BuiltinGroup::$group,
        }
    };
}

mod diagnostics;
mod integration;
mod primary;

const PAGES: [BuiltinPage;
    primary::PAGES.len() + diagnostics::PAGES.len() + integration::PAGES.len()] =
    collect_pages([primary::PAGES, diagnostics::PAGES, integration::PAGES]);

const fn collect_pages<const N: usize>(parts: [&[BuiltinPage]; 3]) -> [BuiltinPage; N] {
    let mut pages = [primary::PAGES[0]; N];
    let mut index = 0;
    let mut part = 0;
    while part < parts.len() {
        let mut position = 0;
        while position < parts[part].len() {
            pages[index] = parts[part][position];
            position += 1;
            index += 1;
        }
        part += 1;
    }
    pages
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn catalog_addresses_open_in_settings_or_are_browser_surfaces() {
        for page in builtin_pages() {
            let raw = format!("sid://{}", page.host);
            match route(&raw) {
                Some(Route::Start) => assert_eq!(page.host, "newtab"),
                Some(Route::Page(url)) => {
                    assert!(
                        matches!(url.host.as_str(), "settings" | "page-source" | "page-qr"),
                        "{raw}"
                    );
                }
                Some(Route::Redirect(target)) => {
                    assert!(
                        matches!(route(&target), Some(Route::Page(url)) if url.host == "settings"),
                        "{raw} redirected to {target}"
                    );
                }
                other => panic!("{raw} routed to {other:?}"),
            }
        }
    }

    #[test]
    fn former_library_addresses_keep_their_search_and_navigation() {
        for (old, expected) in [
            (
                "sid://history/?q=rust#results",
                "sid://settings/history?q=rust#results",
            ),
            ("chrome://history/clear", "sid://settings/history/clear"),
            ("sid://bookmarks", "sid://settings/bookmarks"),
            ("chrome://downloads", "sid://settings/downloads/history"),
            ("sid://flags", "sid://settings/performance"),
            ("sid://extensions-internals", "sid://settings/extensions"),
        ] {
            assert_eq!(route(old), Some(Route::Redirect(expected.into())));
        }
    }

    #[test]
    fn aliases_and_chrome_names_resolve() {
        assert!(
            matches!(route("sid://help"), Some(Route::Redirect(target)) if target == "sid://settings/help")
        );
        for address in [
            "sid://about",
            "sid://version",
            "sid://versions",
            "chrome://chrome-urls",
        ] {
            assert_eq!(
                route(address),
                Some(Route::Redirect("sid://settings/help".into()))
            );
        }
        assert!(
            matches!(route("about:plugins"), Some(Route::Redirect(target)) if target == "sid://settings/extensions")
        );
        assert!(matches!(route("sid://new-tab-page"), Some(Route::Start)));
        assert!(
            matches!(route("sid://omnibox"), Some(Route::Redirect(target)) if target == "sid://settings/system/omnibox-internals")
        );
        match route("chrome://settings/onStartup") {
            Some(Route::Page(url)) => {
                assert_eq!(url.host, "settings");
                assert_eq!(url.path, "onStartup");
            }
            other => panic!("{other:?}"),
        }
        assert_eq!(
            route("sid://crash/browser/use-after-free"),
            Some(Route::Redirect(
                "sid://settings/system/crash/browser/use-after-free".into()
            )),
        );
        assert!(route("about:blank").is_none());
        assert!(route("about:srcdoc").is_none());
        assert!(route("sid://user:pass@settings").is_none());
        assert!(route("https://example.org").is_none());
        assert!(route("sid://settings/../version").is_none());
    }
}
