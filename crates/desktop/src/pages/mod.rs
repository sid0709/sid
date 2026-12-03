mod builtin;
mod frame;
mod settings;

use std::sync::{Arc, Mutex, MutexGuard};

use browser_core::{
    Bookmark, BookmarkBar, InternalUrl, Link, Profile, Route, SearchEngine, SitePreferences, route,
};
use engine_cef::{Engine, InternalPage, InternalRequest};

use frame::esc;

const SID_VERSION: &str = env!("CARGO_PKG_VERSION");
// Match the Chromium and CEF runtime in third_party/cef/manifest.toml.
const CHROMIUM_VERSION: &str = "156.0.8078.100";
const CEF_VERSION: &str = "156.0.31";

#[derive(Clone)]
pub(crate) struct PageSnapshot {
    light: bool,
    follow_system_theme: bool,
    agent_panel_left: bool,
    show_download_button: bool,
    show_home_button: bool,
    accent: Option<u32>,
    guest: bool,
    system_light: bool,
    search_engine: SearchEngine,
    restore_session: bool,
    site: SitePreferences,
    bookmark_bar: BookmarkBar,
    show_full_urls: bool,
    horizontal_tabs: bool,
    hide_tabs: bool,
    start_color: usize,
    start_clock: bool,
    start_greeting: bool,
    start_shortcuts: bool,
    agent_open: bool,
    profile_name: String,
    profile_path: String,
    history: Vec<(String, String)>,
    bookmarks: Vec<(String, String)>,
    tabs: Vec<(String, String)>,
}

pub(crate) struct PageUpdate {
    pub light: bool,
    pub follow_system_theme: bool,
    pub agent_panel_left: bool,
    pub show_download_button: bool,
    pub show_home_button: bool,
    pub accent: Option<u32>,
    pub open_profiles: bool,
    pub reveal_agent_config: bool,
    pub search_engine: SearchEngine,
    pub restore_session: bool,
    pub site: SitePreferences,
    pub bookmark_bar: BookmarkBar,
    pub show_full_urls: bool,
    pub horizontal_tabs: bool,
    pub hide_tabs: bool,
    pub start_color: usize,
    pub start_clock: bool,
    pub start_greeting: bool,
    pub start_shortcuts: bool,
    pub agent_open: bool,
    pub clear_history: bool,
}

struct State {
    snapshot: PageSnapshot,
    pending: bool,
    clear_history: bool,
    open_profiles: bool,
    reveal_agent_config: bool,
}

#[derive(Clone)]
pub(crate) struct Pages(Arc<Mutex<State>>);

impl Pages {
    pub(crate) fn new(engine: &mut Engine, profile: &Profile, guest: bool) -> Self {
        let pages = Self(Arc::new(Mutex::new(State {
            snapshot: snapshot(
                profile,
                false,
                "Guest",
                "Guest session",
                guest,
                profile.light,
            ),
            pending: false,
            clear_history: false,
            open_profiles: false,
            reveal_agent_config: false,
        })));
        let provider = pages.clone();
        engine.set_internal_pages(move |request| provider.respond(request));
        pages
    }

    pub(crate) fn publish(
        &self,
        profile: &Profile,
        agent_open: bool,
        name: &str,
        path: &str,
        system_light: bool,
        tabs: &browser_core::Tabs,
    ) {
        let mut state = self.lock();
        if !state.pending {
            state.snapshot = snapshot(
                profile,
                agent_open,
                name,
                path,
                state.snapshot.guest,
                system_light,
            );
            state.snapshot.tabs = tabs
                .iter()
                .map(|tab| (tab.label().into(), tab.address.clone()))
                .collect();
        }
    }

    pub(crate) fn take_update(&self) -> Option<PageUpdate> {
        let mut state = self.lock();
        if !std::mem::take(&mut state.pending) {
            return None;
        }
        let clear_history = std::mem::take(&mut state.clear_history);
        let open_profiles = std::mem::take(&mut state.open_profiles);
        let reveal_agent_config = std::mem::take(&mut state.reveal_agent_config);
        let snap = &state.snapshot;
        Some(PageUpdate {
            light: snap.light,
            follow_system_theme: snap.follow_system_theme,
            agent_panel_left: snap.agent_panel_left,
            show_download_button: snap.show_download_button,
            show_home_button: snap.show_home_button,
            accent: snap.accent,
            open_profiles,
            reveal_agent_config,
            search_engine: snap.search_engine,
            restore_session: snap.restore_session,
            site: snap.site.clone(),
            bookmark_bar: snap.bookmark_bar,
            show_full_urls: snap.show_full_urls,
            horizontal_tabs: snap.horizontal_tabs,
            hide_tabs: snap.hide_tabs,
            start_color: snap.start_color,
            start_clock: snap.start_clock,
            start_greeting: snap.start_greeting,
            start_shortcuts: snap.start_shortcuts,
            agent_open: snap.agent_open,
            clear_history,
        })
    }

    fn lock(&self) -> MutexGuard<'_, State> {
        self.0.lock().unwrap_or_else(|error| error.into_inner())
    }

    fn respond(&self, request: InternalRequest) -> InternalPage {
        let Some(routed) = route(&request.url) else {
            return html(404, "Sid", missing_html(&request.url), false);
        };
        match routed {
            Route::Start => redirect("about:blank", 302),
            Route::Redirect(target) => redirect(&target, 302),
            Route::Page(url) => {
                if url.host == "settings"
                    && let Some(action) = url.path.strip_prefix("apply/")
                {
                    let mut state = self.lock();
                    let Some(form) = request.form.as_deref() else {
                        return html(403, "Settings", "<h1>Open Settings to change this preference</h1><p><a href=\"sid://settings\">Settings</a></p>".into(), state.snapshot.light);
                    };
                    if !state.mutate(action, form) {
                        return html(400, "Settings", "<h1>Invalid setting</h1><p><a href=\"sid://settings\">Settings</a></p>".into(), state.snapshot.light);
                    }
                    return redirect(&back_target(&url.query), 303);
                }
                let snapshot = self.lock().snapshot.clone();
                render_page(url, &snapshot, &request)
            }
        }
    }
}

fn snapshot(
    profile: &Profile,
    agent_open: bool,
    name: &str,
    path: &str,
    guest: bool,
    system_light: bool,
) -> PageSnapshot {
    PageSnapshot {
        light: profile.light,
        follow_system_theme: profile.follow_system_theme,
        agent_panel_left: profile.agent_panel_left,
        show_download_button: profile.show_download_button,
        show_home_button: profile.show_home_button,
        accent: profile.accent,
        guest,
        system_light,
        search_engine: profile.search_engine,
        restore_session: profile.restore_session,
        site: profile.site_preferences.clone(),
        bookmark_bar: profile.bookmark_bar,
        show_full_urls: profile.show_full_urls,
        horizontal_tabs: profile.horizontal_tabs,
        hide_tabs: profile.hide_tabs,
        start_color: profile.start_color,
        start_clock: profile.start_clock,
        start_greeting: profile.start_greeting,
        start_shortcuts: profile.start_shortcuts,
        agent_open,
        profile_name: name.into(),
        profile_path: path.into(),
        history: pairs(&profile.history),
        bookmarks: bookmark_pairs(&profile.bookmarks),
        tabs: Vec::new(),
    }
}

fn render_page(url: InternalUrl, snap: &PageSnapshot, request: &InternalRequest) -> InternalPage {
    let (body, status) = if url.host == "settings" {
        settings::page(&url, snap)
    } else {
        builtin::render(&url, snap, request)
    };
    // This marker is emitted only by built-in forms. User data is HTML-escaped.
    let form_token = format!(
        r#"<input type="hidden" name="sid_form_token" value="{}">"#,
        esc(&request.form_token),
    );
    let body = body.replace("<!--sid-form-token-->", &form_token);
    InternalPage {
        status,
        mime: "text/html".into(),
        body: body.into_bytes(),
        redirect: None,
    }
}

impl State {
    fn mutate(&mut self, action: &str, form: &str) -> bool {
        let form: std::collections::HashMap<_, _> =
            url::form_urlencoded::parse(form.as_bytes()).collect();
        let value = form.get("value").map(|value| value.as_ref()).unwrap_or("");
        let enabled = match value {
            "on" => true,
            "off" => false,
            _ => false,
        };
        let toggle = matches!(value, "on" | "off");
        let snap = &mut self.snapshot;
        match action {
            "theme" => match value {
                "system" => {
                    snap.follow_system_theme = true;
                    snap.light = snap.system_light;
                }
                "light" | "dark" => {
                    snap.follow_system_theme = false;
                    snap.light = value == "light";
                }
                _ => return false,
            },
            "profiles" if value == "open" => self.open_profiles = true,
            "agent-config" if value == "open" => self.reveal_agent_config = true,
            "reset" if value == "confirm" => {
                let profile = Profile::default();
                snap.light = snap.system_light;
                snap.accent = profile.accent;
                snap.show_home_button = profile.show_home_button;
                snap.show_download_button = profile.show_download_button;
                snap.agent_panel_left = profile.agent_panel_left;
                snap.follow_system_theme = true;
                snap.search_engine = profile.search_engine;
                snap.restore_session = profile.restore_session;
                snap.site = profile.site_preferences;
                snap.bookmark_bar = profile.bookmark_bar;
                snap.show_full_urls = profile.show_full_urls;
                snap.horizontal_tabs = profile.horizontal_tabs;
                snap.hide_tabs = profile.hide_tabs;
                snap.start_color = profile.start_color;
                snap.start_clock = profile.start_clock;
                snap.start_greeting = profile.start_greeting;
                snap.start_shortcuts = profile.start_shortcuts;
            }
            "accent" => {
                snap.accent = if value == "sid" {
                    None
                } else {
                    let value = value.strip_prefix('#').unwrap_or(value);
                    if value.len() != 6 {
                        return false;
                    }
                    let Ok(color) = u32::from_str_radix(value, 16) else {
                        return false;
                    };
                    Some(color)
                };
            }
            "home-button" if toggle => snap.show_home_button = enabled,
            "download-button" if toggle => snap.show_download_button = enabled,
            "agent-panel-left" if toggle => snap.agent_panel_left = enabled,
            "full-urls" if toggle => snap.show_full_urls = enabled,
            "horizontal-tabs" if toggle => snap.horizontal_tabs = enabled,
            "hide-tabs" if toggle => snap.hide_tabs = enabled,
            "start-clock" if toggle => snap.start_clock = enabled,
            "start-greeting" if toggle => snap.start_greeting = enabled,
            "start-shortcuts" if toggle => snap.start_shortcuts = enabled,
            "agent" if toggle => snap.agent_open = enabled,
            "restore-session" if toggle && !snap.guest => snap.restore_session = enabled,
            "javascript" if toggle && !snap.guest => snap.site.javascript = enabled,
            "images" if toggle && !snap.guest => snap.site.images = enabled,
            "popups" if toggle && !snap.guest => snap.site.popups = enabled,
            "pdf" if toggle => snap.site.download_pdf = enabled,
            "bookmark-bar" => {
                snap.bookmark_bar = match value {
                    "always" => BookmarkBar::Always,
                    "start" => BookmarkBar::StartPage,
                    "hidden" => BookmarkBar::Hidden,
                    _ => return false,
                };
            }
            "search-engine" => {
                let Some(engine) = SearchEngine::ALL
                    .into_iter()
                    .find(|engine| engine.key() == value)
                else {
                    return false;
                };
                snap.search_engine = engine;
            }
            "clear-history" if value == "confirm" => {
                snap.history.clear();
                self.clear_history = true;
            }
            "start-color" => {
                let Ok(color @ 0..=3) = value.parse::<usize>() else {
                    return false;
                };
                snap.start_color = color;
            }
            "site-rule" => {
                let Some(origin) = site_origin(value) else {
                    return false;
                };
                let rule = browser_core::SiteRule {
                    javascript: choice(form.get("javascript").map(|value| value.as_ref())),
                    images: choice(form.get("images").map(|value| value.as_ref())),
                    popups: choice(form.get("popups").map(|value| value.as_ref())),
                };
                if rule == browser_core::SiteRule::default() {
                    snap.site.rules.remove(&origin);
                } else {
                    snap.site.rules.insert(origin, rule);
                }
            }
            _ => return false,
        }
        self.pending = true;
        true
    }
}

fn choice(value: Option<&str>) -> Option<bool> {
    match value {
        Some("allow") => Some(true),
        Some("block") => Some(false),
        _ => None,
    }
}

fn site_origin(input: &str) -> Option<String> {
    let input = input.trim();
    let address = if input.contains("://") {
        input.to_owned()
    } else {
        format!("https://{input}")
    };
    let url = url::Url::parse(&address).ok()?;
    if !matches!(url.scheme(), "http" | "https")
        || !url.username().is_empty()
        || url.password().is_some()
    {
        return None;
    }
    Some(url.origin().ascii_serialization())
}

fn back_target(query: &str) -> String {
    let value = query
        .split('&')
        .find_map(|pair| {
            let (key, value) = pair.split_once('=').unwrap_or((pair, ""));
            (key == "back").then_some(value)
        })
        .unwrap_or("");
    if value.is_empty() {
        return "sid://settings".into();
    }
    let safe = value.split('/').all(|segment| {
        !segment.is_empty()
            && segment
                .bytes()
                .all(|byte| byte.is_ascii_alphanumeric() || byte == b'-')
    });
    if safe {
        format!("sid://settings/{value}")
    } else {
        "sid://settings".into()
    }
}

fn redirect(url: &str, status: i32) -> InternalPage {
    InternalPage {
        status,
        mime: "text/html".into(),
        body: format!(r#"<!DOCTYPE html><meta charset="utf-8"><title>Sid</title><p><a href="{}">Continue</a></p>"#, esc(url)).into_bytes(),
        redirect: Some(url.to_string()),
    }
}

fn html(status: i32, title: &str, body: String, light: bool) -> InternalPage {
    InternalPage {
        status,
        mime: "text/html".into(),
        body: frame::document(light, title, "", &body, "").into_bytes(),
        redirect: None,
    }
}

fn missing_html(raw: &str) -> String {
    format!(
        r#"<h1>Page not available</h1><p class="note"><code>{}</code> is not a Sid address.</p><p><a href="sid://settings">Open Settings</a></p>"#,
        esc(raw)
    )
}

fn pairs(links: &[Link]) -> Vec<(String, String)> {
    links
        .iter()
        .map(|link| (link.title.clone(), link.url.clone()))
        .collect()
}

fn bookmark_pairs(bookmarks: &[Bookmark]) -> Vec<(String, String)> {
    let mut pairs = Vec::new();
    for entry in bookmarks {
        match entry {
            Bookmark::Page(link) => pairs.push((link.title.clone(), link.url.clone())),
            Bookmark::Folder { title, pages } => {
                for page in pages {
                    pairs.push((format!("{title} / {}", page.title), page.url.clone()));
                }
            }
        }
    }
    pairs
}
