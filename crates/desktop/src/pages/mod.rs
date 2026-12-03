mod mutations;
mod operations;

pub(crate) use operations::Operation;
mod builtin;
mod context_documents;
mod frame;
mod settings;
mod snapshot;

use snapshot::{PageSnapshot, snapshot};

use std::sync::{Arc, Mutex, MutexGuard};

use browser_core::{
    BookmarkBar, BrowserPreferences, InternalUrl, Profile, Route, SearchEngine, SitePreferences,
    route,
};
use engine_cef::{Engine, InternalPage, InternalRequest};

use frame::esc;

const SID_VERSION: &str = env!("CARGO_PKG_VERSION");
// Match the Chromium and CEF runtime in third_party/cef/manifest.toml.
const CHROMIUM_VERSION: &str = "156.0.8078.100";
const CEF_VERSION: &str = "156.0.31";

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
    pub preferences: BrowserPreferences,
    pub operations: Vec<Operation>,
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
    context_documents: context_documents::Documents,
    pending: bool,
    clear_history: bool,
    open_profiles: bool,
    reveal_agent_config: bool,
    operations: Vec<Operation>,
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
            context_documents: context_documents::Documents::default(),
            pending: false,
            clear_history: false,
            open_profiles: false,
            reveal_agent_config: false,
            operations: Vec::new(),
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
        graphics: (bool, bool),
    ) {
        let mut state = self.lock();
        if !state.pending {
            let status = state.snapshot.status.take();
            state.snapshot = snapshot(
                profile,
                agent_open,
                name,
                path,
                state.snapshot.guest,
                system_light,
            );
            state.snapshot.status = status;
            state.snapshot.graphics = graphics;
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
        let operations = std::mem::take(&mut state.operations);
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
            preferences: snap.preferences.clone(),
            operations,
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

    pub(crate) fn status(&self, message: impl Into<String>, error: bool) {
        self.lock().snapshot.status = Some((message.into(), error));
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
                    state.snapshot.status = None;
                    if !state.mutate(action, form) {
                        state.snapshot.status =
                            Some(("Check the values and try again.".into(), true));
                    }
                    return redirect(&back_target(&url.query), 303);
                }
                let state = self.lock();
                if matches!(url.host.as_str(), "page-source" | "page-qr") {
                    return state.context_documents.render(&url, state.snapshot.light);
                }
                let snapshot = state.snapshot.clone();
                drop(state);
                render_page(url, &snapshot, &request)
            }
        }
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

fn back_target(query: &str) -> String {
    let mut query = url::form_urlencoded::parse(query.as_bytes());
    let value = query
        .by_ref()
        .find(|(key, _)| key == "back")
        .map_or_else(String::new, |(_, value)| value.into_owned());
    let safe = !value.is_empty()
        && value.split('/').all(|segment| {
            !segment.is_empty()
                && segment
                    .bytes()
                    .all(|byte| byte.is_ascii_alphanumeric() || byte == b'-')
        });
    if !safe {
        return "sid://settings".into();
    }
    if value == "content/site"
        && let Some(origin) = query
            .find(|(key, _)| key == "origin")
            .and_then(|(_, value)| browser_core::site_origin(&value))
    {
        let args = url::form_urlencoded::Serializer::new(String::new())
            .append_pair("origin", &origin)
            .finish();
        return format!("sid://settings/content/site?{args}");
    }
    format!("sid://settings/{value}")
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
