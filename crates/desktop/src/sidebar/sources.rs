//! The sources of an answer: the web pages a run's tab went to, or the page a picked part came
//! from, shown under the answer as links the person can open.

use browser_core::Tabs;

/// Sources an answer lists at most.
const SHOWN: usize = 6;

/// Keeps a web page in `visited`, once, the latest last.
pub(super) fn remember(visited: &mut Vec<String>, address: &str) {
    if browser_core::web_address(address).is_none()
        || !(address.starts_with("http://") || address.starts_with("https://"))
    {
        return;
    }
    visited.retain(|known| known != address);
    visited.push(address.to_owned());
    if visited.len() > 20 {
        visited.remove(0);
    }
}

/// The latest pages, newest first, each named by an open tab's title when one shows it, else
/// by its host.
pub(super) fn labelled(visited: &[String], tabs: &Tabs) -> Vec<(String, String)> {
    visited
        .iter()
        .rev()
        .take(SHOWN)
        .map(|address| {
            let title = tabs
                .iter()
                .find(|tab| tab.address == *address && !tab.title.trim().is_empty())
                .map(|tab| tab.title.clone())
                .or_else(|| {
                    url::Url::parse(address)
                        .ok()
                        .and_then(|url| url.host_str().map(str::to_owned))
                })
                .unwrap_or_else(|| address.clone());
            (title, address.clone())
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn web_pages_are_kept_once_latest_last() {
        let mut visited = Vec::new();
        for address in [
            "https://a.example/",
            "sid://newtab",
            "https://b.example/x",
            "https://a.example/",
        ] {
            remember(&mut visited, address);
        }
        assert_eq!(visited, ["https://b.example/x", "https://a.example/"]);
        let labelled = labelled(&visited, &Tabs::default());
        assert_eq!(
            labelled,
            [
                ("a.example".to_owned(), "https://a.example/".to_owned()),
                ("b.example".into(), "https://b.example/x".into()),
            ]
        );
    }
}
