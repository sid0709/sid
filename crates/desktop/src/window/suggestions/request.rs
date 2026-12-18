use super::*;
use crate::chrome::{BarLayout, RailMode};

impl BrowserWindow {
    pub(in crate::window) fn request_suggestions(
        &mut self,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        // Typed text may be completed inline. That completion is an edit as well, so it is
        // looked at once more, and then only the typed part is searched for.
        if self.address.update(cx, |input, _| input.take_typed())
            && let Some(suffix) = self.inline_completion(cx)
        {
            self.address
                .update(cx, |input, cx| input.complete(&suffix, cx));
            return;
        }
        let (query, focused) = {
            let input = self.address.read(cx);
            (
                input.typed().trim().to_owned(),
                input.focus_handle(cx).is_focused(window),
            )
        };
        // Focusing the bar selects the page's own address, which nobody has typed.
        if query.is_empty()
            || !focused
            || query == visible_address(&self.tabs)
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
        self.suggestions.query.clone_from(&query);
        self.suggestions.local = self.local_suggestions(&query);
        let web = self.suggestion_query(window, cx);
        self.show_suggestions(window, cx);
        let Some((engine, query)) = web else {
            return;
        };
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
                browser.suggestions.web = values.into_iter().map(Suggestion::Search).collect();
                browser.show_suggestions(window, cx);
            });
        }));
    }

    fn suggestion_query(&self, window: &Window, cx: &gpui::App) -> Option<(SearchEngine, String)> {
        let input = self.address.read(cx);
        let query = input.typed().trim();
        let engine = self.profile.search_engine;
        let prefs = &self.profile.preferences;
        let keyword = query.split_whitespace().next().unwrap_or("");
        if self.profile_id.is_none()
            // Asked from this computer itself, past the profile's proxy.
            || self.uses_proxy(cx)
            || self.kind.is_private()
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

    fn show_suggestions(&mut self, window: &Window, cx: &mut Context<Self>) {
        let ask = self.ask_suggestion();
        let values: Vec<Suggestion> = self
            .suggestions
            .local
            .iter()
            .chain(&self.suggestions.web)
            .cloned()
            .chain(ask)
            .collect();
        let empty = values.is_empty();
        self.suggestions.values = values;
        if empty {
            if self.popup == Some(Popup::SearchSuggestions) {
                self.dismiss_popup();
                cx.notify();
            }
            return;
        }
        self.popup = Some(Popup::SearchSuggestions);
        let width = window.viewport_size().width.to_f64() as f32;
        let horizontal = self.uses_horizontal_tabs(width);
        let layout = BarLayout::of(horizontal, RailMode::of(&self.profile, horizontal));
        // Under the address: in the sidebar when the address is there, else under the toolbar,
        // in the middle of the page.
        let (left, top) = if layout == BarLayout::Side {
            (
                f32::from(design_tokens::rail::PAD_LEFT),
                crate::chrome::tabs::address_end() + 6.,
            )
        } else {
            let body_width = width - self.sidebar.width(width);
            ((body_width - 320.) / 2., layout.top() + layout.height())
        };
        self.popup_anchor = Some(point(px(left), px(top - 24.)));
        cx.notify();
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
