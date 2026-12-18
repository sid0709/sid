use super::*;

impl BrowserWindow {
    pub(in crate::window) fn request_suggestions(
        &mut self,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        // The list is the command bar's: with the bar closed there is nothing to list.
        if self.popup != Some(Popup::CommandBar) {
            return;
        }
        // Typed text may be completed inline. That completion is an edit as well, so it is
        // looked at once more, and then only the typed part is searched for.
        if self.address.update(cx, |input, _| input.take_typed())
            && let Some(suffix) = self.inline_completion(cx)
        {
            self.address
                .update(cx, |input, cx| input.complete(&suffix, cx));
            return;
        }
        let query = self.address.read(cx).typed().trim().to_owned();
        // Focusing the bar selects the page's own address, which nobody has typed.
        if query.is_empty() || query == visible_address(&self.tabs) {
            if !self.suggestions.idle {
                self.show_idle(cx);
            }
            return;
        }
        if !self.suggestions.idle && self.suggestions.query == query {
            return;
        }
        self.suggestions = Suggestions {
            query: query.clone(),
            ..Suggestions::default()
        };
        self.suggestions.local = self.local_suggestions(&query);
        let web = self.suggestion_query(window, cx);
        self.show_suggestions(false, cx);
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
                browser.show_suggestions(true, cx);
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
            || self.popup != Some(Popup::CommandBar)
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

    /// Lists what the address says nothing of yet: the other tabs of the workspace and what can
    /// be done.
    pub(in crate::window) fn show_idle(&mut self, cx: &mut Context<Self>) {
        self.suggestions = Suggestions::default();
        self.suggestions.values = self.idle_suggestions();
        self.suggestions.idle = true;
        self.suggestions.selected = (!self.suggestions.values.is_empty()).then_some(0);
        self.command_scroll
            .set_offset(gpui::point(gpui::px(0.), gpui::px(0.)));
        cx.notify();
    }

    /// Lists where the typed text goes and what matches it, the groups each in its place. With
    /// `keep`, the highlight stays on its row where rows came in above it (what the search engine
    /// answered late), else it goes to the first row, which is what Return does.
    fn show_suggestions(&mut self, keep: bool, cx: &mut Context<Self>) {
        let query = self.suggestions.query.clone();
        let mut values: Vec<Suggestion> = Vec::new();
        if scope(&query).0.is_none() {
            values.extend(self.go_suggestions(&query));
        }
        values.extend(
            self.suggestions
                .local
                .iter()
                .chain(&self.suggestions.web)
                .cloned(),
        );
        // The groups keep their order, and the rows in each theirs.
        values.sort_by_key(|value| value.group(false));
        let before = &self.suggestions.values;
        let at = before
            .iter()
            .filter(|value| value.group(false) < Group::Suggestions)
            .count();
        let added = values.len().saturating_sub(before.len());
        self.suggestions.selected = if keep {
            self.suggestions
                .selected
                .map(|row| if row >= at { row + added } else { row })
        } else {
            matches!(values.first(), Some(Suggestion::Go { .. })).then_some(0)
        };
        self.suggestions.values = values;
        self.suggestions.idle = false;
        if !keep {
            self.suggestions.moved = false;
            self.command_scroll
                .set_offset(gpui::point(gpui::px(0.), gpui::px(0.)));
        }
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
