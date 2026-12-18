use browser_core::{Route, route};
use engine_cef::{InternalPage, InternalRequest};

use super::{Pages, frame, frame::esc, settings};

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
                // What the page behind Graphics and Media codecs found out about the engine.
                if url.host == "settings"
                    && url.path == "apply/probe"
                    && let Some(form) = request.form.take().map(zeroize::Zeroizing::new)
                {
                    self.probes().tell(&form);
                    return unchanged();
                }
                let state = self.lock();
                let light = state.snapshot.is_light();
                if matches!(url.host.as_str(), "page-source" | "page-qr") {
                    return state.context_documents.render(&url, light);
                }
                drop(state);
                let (body, status) = settings::page(&url, light);
                // This marker is emitted only by built-in forms. User data is HTML-escaped.
                let form_token = format!(
                    r#"<input type="hidden" name="sid_form_token" value="{}">"#,
                    esc(&request.form_token),
                );
                InternalPage {
                    status,
                    mime: "text/html".into(),
                    body: body
                        .replace("<!--sid-form-token-->", &form_token)
                        .into_bytes(),
                    redirect: None,
                }
            }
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
