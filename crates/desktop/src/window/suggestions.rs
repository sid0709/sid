use std::{collections::HashSet, time::Duration};

use browser_core::{
    Bookmark, Link, NEW_TAB, SearchEngine, TabId, instant_answer, resolve_address_with_search,
    search_address,
};
use gpui::{
    AppContext as _, ClipboardItem, Context, Focusable as _, Task, Timer, Window, point, px,
};

use super::{BrowserWindow, address_actions, visible_address};
use crate::chrome::popup::Popup;

/// How many matches of each kind a plain query lists.
const LIMIT: usize = 3;
const HISTORY_LIMIT: usize = 4;
/// How many matches a scope such as `@history` lists.
const SCOPE_LIMIT: usize = 10;

#[derive(Default)]
pub(super) struct Suggestions {
    query: String,
    task: Option<Task<()>>,
    /// What the browser itself knows: an answer, commands, tabs, bookmarks and history.
    local: Vec<Suggestion>,
    /// What the search engine suggests.
    web: Vec<Suggestion>,
    values: Vec<Suggestion>,
    pub(super) selected: Option<usize>,
}

#[derive(Clone)]
pub(crate) enum Suggestion {
    Search(String),
    Bookmark(Link),
    History(Link),
    Tab {
        id: TabId,
        title: String,
        address: String,
    },
    Answer {
        question: String,
        answer: String,
    },
    Command(usize),
    Ask(String),
}

impl Suggestion {
    pub(crate) fn label(&self) -> String {
        match self {
            Self::Search(query) => query.clone(),
            Self::Bookmark(link) | Self::History(link) => {
                if link.title.is_empty() {
                    link.url.clone()
                } else {
                    link.title.clone()
                }
            }
            Self::Tab { title, address, .. } => {
                if title.is_empty() {
                    address.clone()
                } else {
                    title.clone()
                }
            }
            Self::Answer { question, answer } => format!("{question} = {answer}"),
            Self::Command(index) => address_actions::COMMANDS[*index].label.to_owned(),
            Self::Ask(text) => format!("Ask Sid: {text}"),
        }
    }

    pub(crate) fn glyph(&self) -> &'static str {
        match self {
            Self::Search(_) => "search",
            Self::Bookmark(_) => "bookmark",
            Self::History(_) => "history",
            Self::Tab { .. } => "globe",
            Self::Answer { .. } => "sliders",
            Self::Command(_) => "gear-fill",
            Self::Ask(_) => "sid-mark",
        }
    }
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Scope {
    Tabs,
    Bookmarks,
    History,
}

/// The scope that a `@tabs`, `@bookmarks` or `@history` keyword starts, and the text after it.
fn scope(query: &str) -> (Option<Scope>, &str) {
    let (keyword, rest) = query.split_once(char::is_whitespace).unwrap_or((query, ""));
    let scope = match keyword {
        "@tabs" => Scope::Tabs,
        "@bookmarks" => Scope::Bookmarks,
        "@history" => Scope::History,
        _ => return (None, query),
    };
    (Some(scope), rest.trim())
}

impl BrowserWindow {
    pub(super) fn request_suggestions(&mut self, window: &mut Window, cx: &mut Context<Self>) {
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

    /// What the browser itself knows that the text matches. A scope keyword lists only its kind.
    fn local_suggestions(&self, query: &str) -> Vec<Suggestion> {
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
    fn inline_completion(&self, cx: &gpui::App) -> Option<String> {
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

    /// The line that sends the text to the agent. A private window, or a profile with AI
    /// turned off, has no agent.
    fn ask_suggestion(&self) -> Option<Suggestion> {
        let (scope, text) = scope(&self.suggestions.query);
        (scope.is_none() && !text.is_empty() && self.uses_ai())
            .then(|| Suggestion::Ask(text.to_owned()))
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
        let top = crate::toolbar::HEIGHT
            + if self.uses_horizontal_tabs(width) {
                crate::chrome::tabs::horizontal_height()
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
        let Some(item) = self.suggestions.values.get(index).cloned() else {
            return;
        };
        self.clear_suggestions(cx);
        match item {
            Suggestion::Search(text) => {
                let address = search_address(self.profile.search_engine.endpoint(), &text);
                self.open_from_address(address, window, cx);
            }
            Suggestion::Bookmark(link) | Suggestion::History(link) => {
                self.open_from_address(link.url, window, cx);
            }
            Suggestion::Tab { id, .. } => {
                self.leave_address(window, cx);
                self.activate_search_result(id, window, cx);
            }
            Suggestion::Answer { answer, .. } => {
                cx.write_to_clipboard(ClipboardItem::new_string(answer));
                self.leave_address(window, cx);
            }
            Suggestion::Command(command) => {
                self.leave_address(window, cx);
                (address_actions::COMMANDS[command].run)(self, window, cx);
            }
            Suggestion::Ask(text) => self.ask_from_address(text, window, cx),
        }
    }

    fn open_from_address(&mut self, address: String, window: &mut Window, cx: &mut Context<Self>) {
        let new_tab = std::mem::take(&mut self.address_new_tab);
        self.open_url(address, new_tab, window, cx);
    }

    /// Puts the address bar back to the current page and gives the focus back to the page.
    fn leave_address(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.address_new_tab = false;
        self.sync_address(cx);
        self.focus_page(window);
    }

    /// Sends what was typed in the address bar to the agent as its request.
    pub(crate) fn ask_from_address(
        &mut self,
        text: String,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if self.kind.is_private() || text.trim().is_empty() {
            return;
        }
        self.clear_suggestions(cx);
        self.leave_address(window, cx);
        if !self.sidebar.open {
            self.toggle_agent(window, cx);
        }
        self.sidebar
            .input
            .update(cx, |input, cx| input.set_text(text, cx));
        self.submit_agent(window, cx);
    }

    /// The start page's Ask button: what was typed in its box goes to the agent and the box is
    /// emptied; with nothing typed, the agent panel opens.
    pub(crate) fn ask_from_start(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.kind.is_private() {
            return;
        }
        let text = self.home_search.read(cx).text().trim().to_owned();
        if !self.sidebar.open {
            self.toggle_agent(window, cx);
        }
        if text.is_empty() {
            return;
        }
        self.home_search
            .update(cx, |input, cx| input.set_text("", cx));
        self.sidebar
            .input
            .update(cx, |input, cx| input.set_text(text, cx));
        self.submit_agent(window, cx);
    }

    /// The Ask button: a question typed in the address bar goes to the agent, otherwise the
    /// agent panel opens as before.
    pub(crate) fn ask_from_toolbar(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let typed = {
            let input = self.address.read(cx);
            input
                .focus_handle(cx)
                .is_focused(window)
                .then(|| input.typed().trim().to_owned())
        };
        match typed {
            Some(text) if !text.is_empty() && scope(&text).0.is_none() => {
                self.ask_from_address(text, window, cx);
            }
            _ => self.toggle_agent(window, cx),
        }
    }
}

/// The rest of `url` after `typed`. Without the scheme, a link shows without `http(s)://` and
/// `www.`, and a bare site without its trailing slash.
fn completion(typed: &str, url: &str, with_scheme: bool) -> Option<String> {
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
