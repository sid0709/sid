use browser_core::{InternalUrl, Route, route};
use engine_cef::{InternalPage, InternalRequest};

use super::{Operation, PageSnapshot, Pages, frame, frame::esc, settings};

impl Pages {
    pub(super) fn respond(&self, request: InternalRequest) -> InternalPage {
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
                if url.host == "settings"
                    && let Some(action) = url.path.strip_prefix("apply/")
                {
                    let mut state = self.lock();
                    let Some(form) = request.form.as_deref() else {
                        return html(403, "Settings", "<h1>Open Settings to change this preference</h1><p><a href=\"sid://settings\">Settings</a></p>".into(), state.snapshot.is_light());
                    };
                    state.snapshot.status = None;
                    if !state.mutate(action, form) {
                        state.snapshot.status =
                            Some(("Check the values and try again.".into(), true));
                    }
                    if action == "agent-model-catalog" {
                        return html(200, "Model catalog", String::new(), state.snapshot.is_light());
                    }
                    return redirect(&back_target(&url.query), 303);
                }
                let mut state = self.lock();
                if url.host == "settings"
                    && matches!(url.path.as_str(), "" | "agent")
                    && !state.snapshot.guest
                    && !state.agent_credentials_requested
                {
                    state.agent_credentials_requested = true;
                    state.pending = true;
                    state.operations.push(Operation::AgentCredentials(
                        crate::sidebar::settings::Change::Inspect,
                    ));
                }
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
                if matches!(url.host.as_str(), "page-source" | "page-qr") {
                    return state
                        .context_documents
                        .render(&url, state.snapshot.is_light());
                }
                let snapshot = state.snapshot.clone();
                drop(state);
                render_page(url, &snapshot, &request)
            }
        }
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
        body: format!(r#"<!DOCTYPE html><meta charset="utf-8"><title>Sid</title><p><a href="{}">Continue</a></p>"#, esc(url)).into_bytes(),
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
    format!(
        r#"<h1>Page not available</h1><p class="note"><code>{}</code> is not a Sid address.</p><p><a href="sid://settings">Open Settings</a></p>"#,
        esc(raw)
    )
}
