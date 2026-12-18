use std::collections::HashMap;

use browser_core::{InternalUrl, Route, route};
use engine_cef::{InternalPage, InternalRequest};

use super::{Operation, PageSnapshot, Pages, State, frame, frame::esc, settings};
use crate::vault::Asked;

impl Pages {
    pub(super) fn respond(&self, mut request: InternalRequest) -> InternalPage {
        let Some(routed) = route(&request.url) else {
            return html(
                404,
                "Sid",
                missing_html(&request.url),
                self.lock().snapshot.is_light(),
            );
        };
        match routed {
            Route::Start => redirect("about:blank", 302),
            Route::Redirect(target) => redirect(&target, 302),
            Route::Page(url) => {
                // The warning about a dangerous site stands on its own, with no Settings around.
                if url.host == "warning" {
                    let light = self.lock().snapshot.is_light();
                    return super::warning::page(&url, &request, light);
                }
                if url.host == "settings"
                    && let Some(name) = url.path.strip_prefix("apply/agent/")
                {
                    return self.apply_agent(name, request.form.as_deref());
                }
                if url.host == "settings"
                    && let Some(action) = url.path.strip_prefix("apply/")
                {
                    let mut state = self.lock();
                    let Some(form) = request.form.take().map(zeroize::Zeroizing::new) else {
                        return html(
                            403,
                            crate::locale::t("Settings"),
                            format!(
                                "<h1>{}</h1><p><a href=\"sid://settings\">{}</a></p>",
                                esc(crate::locale::t("Open Settings to change this preference")),
                                esc(crate::locale::t("Settings"))
                            ),
                            state.snapshot.is_light(),
                        );
                    };
                    // The Memory Vault page draws itself again from what comes back to it, so
                    // its forms leave it where it is.
                    if action == "vault" {
                        state.ask_vault(&form);
                        return unchanged();
                    }
                    // The shortcut recorder asks the engine to give it the next chord pressed, which
                    // a page cannot see for itself (`engine_cef::record_next_shortcut`).
                    if action == "record-shortcut" {
                        engine_cef::record_next_shortcut(
                            form_value(&form).as_deref() == Some("on"),
                        );
                        return unchanged();
                    }
                    // What the page behind Graphics and Media codecs found out about the engine.
                    if action == "probe" {
                        self.probes().tell(&form);
                        return unchanged();
                    }
                    if action == "drag-download" {
                        state.download_drag =
                            download_drag_id(&form).map(|id| (id, std::time::Instant::now()));
                        return unchanged();
                    }
                    state.snapshot.status = None;
                    if !state.mutate(action, &form) {
                        state.snapshot.status = Some((
                            crate::locale::t("Check the values and try again.").into(),
                            true,
                        ));
                    }
                    return redirect(&back_target(&url.query), 303);
                }
                let mut state = self.lock();
                if request.form.is_none()
                    && url.host == "settings"
                    && matches!(
                        url.path.as_str(),
                        "sign-in"
                            | "signin"
                            | "passwords"
                            | "autofill"
                            | "payments"
                            | "addresses"
                            | "connected-apps"
                            | "apps"
                            | "plugins"
                            | "memory"
                            | "vault"
                    )
                    && !state.snapshot.guest
                    && !state.private_requested
                {
                    state.private_requested = true;
                    state.pending = true;
                    state
                        .operations
                        .push(Operation::Private(crate::private_data::Change::Refresh));
                }
                if request.form.is_none()
                    && url.host == "settings"
                    && matches!(url.path.as_str(), "memory" | "vault")
                {
                    state.vault_shown();
                }
                if request.form.is_none() && url.host == "settings" && url.path == "diary" {
                    state.diary_opened = true;
                }
                if request.form.is_none() && url.host == "settings" && url.path == "connected-apps"
                {
                    state.connect_opened = true;
                }
                if matches!(url.host.as_str(), "page-source" | "page-qr") {
                    return state
                        .context_documents
                        .render(&url, state.snapshot.is_light());
                }
                let mut snapshot = state.snapshot.clone();
                if url.host == "settings" {
                    snapshot.agent = Some(self.agent_view(&state));
                }
                drop(state);
                render_page(url, &snapshot, &request)
            }
        }
    }
}

/// The form's one `value` field.
fn form_value(form: &str) -> Option<String> {
    url::form_urlencoded::parse(form.as_bytes())
        .find_map(|(field, value)| (field == "value").then(|| value.into_owned()))
}

fn download_drag_id(form: &str) -> Option<u32> {
    let mut ids = url::form_urlencoded::parse(form.as_bytes())
        .filter_map(|(field, value)| (field == "value").then_some(value));
    let id = ids.next()?.parse().ok()?;
    ids.next().is_none().then_some(id)
}

impl State {
    fn ask_vault(&mut self, form: &str) {
        if self.snapshot.guest {
            return;
        }
        let fields: HashMap<_, _> = url::form_urlencoded::parse(form.as_bytes()).collect();
        let field = |name: &str| fields.get(name).map(|value| value.as_ref());
        if let Some(asked) = Asked::parse(field) {
            self.vault_requests.push(asked);
        }
    }

    fn vault_shown(&mut self) {
        if !self.snapshot.guest {
            self.vault_requests.push(Asked {
                page: String::new(),
                number: 0,
                request: crate::vault::Request::Shown,
            });
        }
    }
}

/// An answer that keeps the browser on the page it is on.
fn unchanged() -> InternalPage {
    InternalPage {
        status: 204,
        mime: "text/plain".into(),
        body: Vec::new(),
        redirect: None,
    }
}

fn render_page(url: InternalUrl, snap: &PageSnapshot, request: &InternalRequest) -> InternalPage {
    let (body, status) = settings::page(&url, snap, request);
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
        body: format!(
            r#"<!DOCTYPE html><meta charset="utf-8"><title>Sid</title><p><a href="{}">{}</a></p>"#,
            esc(url),
            esc(crate::locale::t("Continue"))
        )
        .into_bytes(),
        redirect: Some(url.to_string()),
    }
}

fn html(status: i32, title: &str, body: String, light: bool) -> InternalPage {
    InternalPage {
        status,
        mime: "text/html".into(),
        body: frame::document(light, title, &body).into_bytes(),
        redirect: None,
    }
}

fn missing_html(raw: &str) -> String {
    let t = crate::locale::t;
    format!(
        r#"<h1>{}</h1><p class="note"><code>{}</code> {}</p><p><a href="sid://settings">{}</a></p>"#,
        esc(t("Page not available")),
        esc(raw),
        esc(t("is not a Sid address.")),
        esc(t("Open Settings")),
    )
}

#[cfg(test)]
mod tests {
    use super::download_drag_id;

    #[test]
    fn a_download_drag_post_names_one_recorded_id() {
        assert_eq!(download_drag_id("sid_form_token=0123&value=42"), Some(42));
        for invalid in [
            "path=/tmp/file",
            "value=file%3A%2F%2F%2Ftmp%2Ffile",
            "value=42&value=43",
            "value=-1",
        ] {
            assert_eq!(download_drag_id(invalid), None, "{invalid}");
        }
    }
}
