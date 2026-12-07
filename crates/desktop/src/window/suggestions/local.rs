use super::*;

impl BrowserWindow {
    /// What the browser itself knows that the text matches. A scope keyword lists only its kind.
    pub(super) fn local_suggestions(&self, query: &str) -> Vec<Suggestion> {
        let (scope, text) = scope(query);
        let needle = text.to_lowercase();
        let matches = |title: &str, url: &str| {
            needle.is_empty()
                || title.to_lowercase().contains(&needle)
                || url.to_lowercase().contains(&needle)
        };
        let limit = |count: usize| {
            if scope.is_some() { SCOPE_LIMIT } else { count }
        };
        let mut out = Vec::new();
        if scope.is_none() {
            out.extend(instant_answer(query).map(|answer| Suggestion::Answer {
                question: query.to_owned(),
                answer,
            }));
            if needle.chars().count() >= 2 {
                out.extend(
                    address_actions::matching(&needle, self.kind.is_private())
                        .into_iter()
                        .take(LIMIT)
                        .map(Suggestion::Command),
                );
            }
        }
        if scope.is_none() || scope == Some(Scope::Tabs) {
            let active = self.tabs.active().map(|tab| tab.id);
            out.extend(
                self.tabs
                    .iter()
                    .filter(|tab| {
                        tab.address != NEW_TAB && (scope.is_some() || Some(tab.id) != active)
                    })
                    .filter(|tab| matches(&tab.title, &tab.address))
                    .take(limit(LIMIT))
                    .map(|tab| Suggestion::Tab {
                        id: tab.id,
                        title: tab.title.clone(),
                        address: tab.address.clone(),
                    }),
            );
        }
        // An open tab is offered as a tab, not again as a bookmark or a visit.
        let mut seen: HashSet<String> = out
            .iter()
            .filter_map(|item| match item {
                Suggestion::Tab { address, .. } => Some(address.clone()),
                _ => None,
            })
            .collect();
        if scope.is_none() || scope == Some(Scope::Bookmarks) {
            out.extend(
                self.bookmark_pages()
                    .filter(|page| matches(&page.title, &page.url) && seen.insert(page.url.clone()))
                    .take(limit(LIMIT))
                    .cloned()
                    .map(Suggestion::Bookmark),
            );
        }
        if scope.is_none() || scope == Some(Scope::History) {
            out.extend(
                self.profile
                    .history
                    .iter()
                    .filter(|page| matches(&page.title, &page.url) && seen.insert(page.url.clone()))
                    .take(limit(HISTORY_LIMIT))
                    .cloned()
                    .map(Suggestion::History),
            );
        }
        out
    }

    fn bookmark_pages(&self) -> impl Iterator<Item = &Link> {
        self.profile
            .bookmarks
            .iter()
            .flat_map(|bookmark| match bookmark {
                Bookmark::Page(page) => std::slice::from_ref(page),
                Bookmark::Folder { pages, .. } => pages,
            })
    }

    /// The rest of a web address that the typed text begins, if there is one to offer.
    pub(super) fn inline_completion(&self, cx: &gpui::App) -> Option<String> {
        let typed = self.address.read(cx).typed();
        if typed.chars().count() < 2
            || typed.len() > 200
            || typed.starts_with('@')
            || typed.chars().any(char::is_whitespace)
        {
            return None;
        }
        let with_scheme = typed.contains("://");
        self.bookmark_pages()
            .map(|page| page.url.as_str())
            .chain(self.profile.history.iter().map(|page| page.url.as_str()))
            .find_map(|url| completion(typed, url, with_scheme))
    }
}

/// The rest of `url` after `typed`. Without the scheme, a link shows without `http(s)://` and
/// `www.`, and a bare site without its trailing slash.
pub(super) fn completion(typed: &str, url: &str, with_scheme: bool) -> Option<String> {
    let rest = url
        .strip_prefix("https://")
        .or_else(|| url.strip_prefix("http://"))?;
    let mut shown = if with_scheme {
        url.to_owned()
    } else {
        rest.strip_prefix("www.").unwrap_or(rest).to_owned()
    };
    if rest.ends_with('/') && rest.matches('/').count() == 1 {
        shown.truncate(shown.trim_end_matches('/').len());
    }
    let head = shown.get(..typed.len())?;
    (shown.len() > typed.len() && head.eq_ignore_ascii_case(typed))
        .then(|| shown[typed.len()..].to_owned())
}
