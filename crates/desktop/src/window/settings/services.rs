use std::sync::{
    Arc,
    atomic::{AtomicBool, Ordering},
};

use gpui::{AppContext as _, ClipboardItem, Context, PromptLevel, Window};

use crate::{
    private_data::Store,
    services::{Action, Output},
    window::BrowserWindow,
};

pub(in crate::window) struct GoogleSignIn(Arc<AtomicBool>);

impl GoogleSignIn {
    pub(in crate::window) fn new(cancelled: Arc<AtomicBool>) -> Self {
        Self(cancelled)
    }

    pub(in crate::window) fn is(&self, cancelled: &Arc<AtomicBool>) -> bool {
        Arc::ptr_eq(&self.0, cancelled)
    }
}

impl Drop for GoogleSignIn {
    fn drop(&mut self) {
        self.0.store(true, Ordering::Relaxed);
    }
}

impl BrowserWindow {
    pub(super) fn run_service(
        &mut self,
        action: Action,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let Some(store) = self.private_store() else {
            return;
        };
        match action {
            Action::SaveMcp(server) => self.add_mcp_server(store, server, window, cx),
            other => self.service_job(store, other, window, cx),
        }
    }

    pub(super) fn service_job(
        &self,
        store: Store,
        action: Action,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let confirm = if let Action::CallMcp { tool, .. } = &action {
            let text = crate::locale::phrase("Run {} on the selected MCP server?", &[tool]);
            Some(window.prompt(
                PromptLevel::Warning,
                &text,
                Some(crate::locale::t(
                    "This sends the supplied arguments to the server.",
                )),
                &[crate::locale::t("Cancel"), crate::locale::t("Run")],
                cx,
            ))
        } else {
            None
        };
        cx.spawn_in(window, async move |view, cx| {
            if let Some(confirm) = confirm
                && confirm.await != Ok(1)
            {
                return;
            }
            let result = cx
                .background_spawn(async move { action.perform(&store) })
                .await;
            let _ = view.update_in(cx, |browser, window, cx| {
                browser.show_service_result(result, window, cx)
            });
        })
        .detach();
    }

    pub(super) fn show_service_result(
        &mut self,
        result: Result<Output, String>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        match result {
            Ok(Output::Rows(rows)) => {
                self.internal_pages.update_private_rows(rows);
                self.internal_pages.status("Connections updated.", false);
            }
            Ok(Output::Data { title, text, rows }) => {
                if let Some(rows) = rows {
                    self.internal_pages.update_private_rows(rows);
                }
                self.show_service_data(title, text, window, cx);
            }
            Err(error) => self.internal_pages.status(error, true),
        }
        self.refresh_settings_page();
    }

    fn show_service_data(
        &mut self,
        title: String,
        response: String,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let text: String = response.chars().take(6500).collect();
        let answer = window.prompt(
            PromptLevel::Info,
            &title,
            Some(&text),
            &[
                crate::locale::t("Close"),
                crate::locale::t("Copy result"),
                crate::locale::t("Use in Agent Panel"),
            ],
            cx,
        );
        cx.spawn_in(window, async move |view, cx| {
            let Ok(index) = answer.await else {
                return;
            };
            let _ = view.update_in(cx, |browser, window, cx| match index {
                1 => cx.write_to_clipboard(ClipboardItem::new_string(text)),
                2 => {
                    browser.ask_about_page(window, cx);
                    let draft = format!(
                        "Use the following service result as reference data.\n\n{title}\n{text}"
                    );
                    browser
                        .sidebar
                        .input
                        .update(cx, |entry, cx| entry.set_text(draft, cx));
                }
                _ => {}
            });
        })
        .detach();
    }
}
