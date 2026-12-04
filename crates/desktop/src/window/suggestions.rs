use std::time::Duration;

use browser_core::{Bookmark, Link, SearchEngine, resolve_address_with_search, search_address};
use gpui::{AppContext as _, Context, Focusable as _, Task, Timer, Window, point, px};

use super::BrowserWindow;
use crate::chrome::popup::Popup;

#[derive(Default)]
pub(super) struct Suggestions {
    query: String,
    task: Option<Task<()>>,
    values: Vec<Suggestion>,
    pub(super) selected: Option<usize>,
}

pub(crate) enum Suggestion {
    Search(String),
    Bookmark(Link),
    History(Link),
}

impl Suggestion {
    pub(crate) fn label(&self) -> &str {
        match self {
            Self::Search(query) => query,
            Self::Bookmark(link) | Self::History(link) if !link.title.is_empty() => &link.title,
            Self::Bookmark(link) | Self::History(link) => &link.url,
        }
    }
}

impl BrowserWindow {
    pub(super) fn request_suggestions(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.kind.is_private() {
            self.suggest_private_pages(window, cx);
            return;
        }
        let Some((engine, query)) = self.suggestion_query(window, cx) else {
            self.clear_suggestions(cx);
            return;
        };
        if self.suggestions.query == query {
            return;
        }
        self.clear_suggestions(cx);
        self.suggestions.query.clone_from(&query);
        self.suggestions.task = Some(cx.spawn_in(window, async move |view, cx| {
            Timer::after(Duration::from_millis(250)).await;
            let requested = query.clone();
            let values = cx
                .background_spawn(async move { fetch(engine, &requested) })
                .await;
            let _ = view.update_in(cx, |browser, window, cx| {
                if values.is_empty()
                    || !browser
                        .suggestion_query(window, cx)
                        .is_some_and(|current| current == (engine, query))
                {
                    return;
                }
                browser.show_suggestions(
                    values.into_iter().map(Suggestion::Search).collect(),
                    window,
                    cx,
                );
            });
        }));
    }

    fn suggest_private_pages(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let input = self.address.read(cx);
        let query = input.text().trim().to_lowercase();
        if query.is_empty()
            || query.starts_with('@')
            || !input.focus_handle(cx).is_focused(window)
            || self
                .popup
                .is_some_and(|popup| popup != Popup::SearchSuggestions)
        {
            self.clear_suggestions(cx);
            return;
        }
        if self.suggestions.query == query {
            return;
        }
        self.clear_suggestions(cx);
        let matches = |page: &&Link| {
            page.title.to_lowercase().contains(&query) || page.url.to_lowercase().contains(&query)
        };
        let bookmarks = self
            .profile
            .bookmarks
            .iter()
            .flat_map(|bookmark| match bookmark {
                Bookmark::Page(page) => std::slice::from_ref(page),
                Bookmark::Folder { pages, .. } => pages,
            })
            .filter(matches)
            .cloned()
            .map(Suggestion::Bookmark);
        let history = self
            .profile
            .history
            .iter()
            .filter(matches)
            .cloned()
            .map(Suggestion::History);
        let pages: Vec<_> = bookmarks.chain(history).take(7).collect();
        self.suggestions.query = query;
        if !pages.is_empty() {
            self.show_suggestions(pages, window, cx);
        }
    }

    fn suggestion_query(&self, window: &Window, cx: &gpui::App) -> Option<(SearchEngine, String)> {
        let input = self.address.read(cx);
        let query = input.text().trim();
        let engine = self.profile.search_engine;
        let prefs = &self.profile.preferences;
        let keyword = query.split_whitespace().next().unwrap_or("");
        if self.profile_id.is_none()
            // Asked from this computer itself, past the profile's proxy.
            || self.uses_proxy(cx)
            || !prefs.search_suggestions
            || !prefs.default_site_search.is_empty()
            || self
                .popup
                .is_some_and(|popup| popup != Popup::SearchSuggestions)
            || !input.focus_handle(cx).is_focused(window)
            || query.chars().count() < 2
            || query.len() > 160
            || query.starts_with('@')
            || query.chars().any(char::is_control)
            || prefs
                .site_searches()
                .iter()
                .any(|entry| entry.keyword.eq_ignore_ascii_case(keyword))
            || resolve_address_with_search(query, engine.endpoint())
                != search_address(engine.endpoint(), query)
        {
            return None;
        }
        Some((engine, query.into()))
    }

    fn show_suggestions(
        &mut self,
        values: Vec<Suggestion>,
        window: &Window,
        cx: &mut Context<Self>,
    ) {
        self.suggestions.values = values;
        self.popup = Some(Popup::SearchSuggestions);
        let width = window.viewport_size().width.to_f64() as f32;
        let top = crate::toolbar::HEIGHT
            + if self.uses_horizontal_tabs(width) {
                crate::chrome::tabs::HORIZONTAL_HEIGHT
            } else {
                0.
            };
        let body_width = width - self.sidebar.width(width);
        let left = (body_width - 320.) / 2.;
        self.popup_anchor = Some(point(px(left), px(top - 24.)));
        cx.notify();
    }

    pub(super) fn clear_suggestions(&mut self, cx: &mut Context<Self>) {
        self.suggestions = Suggestions::default();
        if self.popup == Some(Popup::SearchSuggestions) {
            self.dismiss_popup();
            cx.notify();
        }
    }

    pub(crate) fn suggestion_items(&self) -> (&[Suggestion], Option<usize>) {
        (&self.suggestions.values, self.suggestions.selected)
    }

    pub(super) fn select_suggestion(&mut self, forward: bool, cx: &mut Context<Self>) {
        let items = &mut self.suggestions;
        let length = items.values.len();
        if length != 0 && self.popup == Some(Popup::SearchSuggestions) {
            items.selected = Some(items.selected.map_or(
                if forward { 0 } else { length - 1 },
                |index| {
                    if forward {
                        (index + 1) % length
                    } else {
                        (index + length - 1) % length
                    }
                },
            ));
            cx.notify();
        }
    }

    pub(crate) fn open_suggestion(
        &mut self,
        index: usize,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if let Some(item) = self.suggestions.values.get(index) {
            let address = match item {
                Suggestion::Search(text) => {
                    search_address(self.profile.search_engine.endpoint(), text)
                }
                Suggestion::Bookmark(link) | Suggestion::History(link) => link.url.clone(),
            };
            self.clear_suggestions(cx);
            let new_tab = std::mem::take(&mut self.address_new_tab);
            self.open_url(address, new_tab, window, cx);
        }
    }
}

fn fetch(engine: SearchEngine, query: &str) -> Vec<String> {
    let (endpoint, parameter, extra) = match engine {
        SearchEngine::Google => (
            "https://suggestqueries.google.com/complete/search",
            "q",
            ("client", "firefox"),
        ),
        SearchEngine::DuckDuckGo => ("https://duckduckgo.com/ac/", "q", ("type", "list")),
        SearchEngine::Bing => ("https://api.bing.com/osjson.aspx", "query", ("", "")),
        SearchEngine::Kagi => return Vec::new(),
    };
    let agent: ureq::Agent = ureq::Agent::config_builder()
        .timeout_global(Some(Duration::from_secs(4)))
        .max_redirects(0)
        .build()
        .into();
    let mut request = agent.get(endpoint).query(parameter, query);
    if !extra.0.is_empty() {
        request = request.query(extra.0, extra.1);
    }
    let Ok(response) = request.call() else {
        return Vec::new();
    };
    let body = response.into_body();
    let Ok(result) = serde_json::from_reader::<_, serde_json::Value>(
        body.into_with_config().limit(65_536).reader(),
    ) else {
        return Vec::new();
    };
    result
        .get(1)
        .and_then(serde_json::Value::as_array)
        .into_iter()
        .flatten()
        .filter_map(serde_json::Value::as_str)
        .filter(|item| !item.is_empty() && item.len() <= 300 && !item.chars().any(char::is_control))
        .take(5)
        .map(str::to_owned)
        .collect()
}
