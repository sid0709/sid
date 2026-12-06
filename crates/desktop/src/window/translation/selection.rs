//! Translating the selected text: it goes out the way the window's pages do, as page
//! translation does, and the translation is shown with a way to copy it.

use gpui::{AppContext as _, ClipboardItem, Context, PromptLevel, Window};

use super::{super::BrowserWindow, service};

/// The most text sent at once, in characters.
const LIMIT: usize = 5_000;

impl BrowserWindow {
    /// Translates `text` into the profile's translation language and shows the result.
    pub(crate) fn translate_selection(
        &mut self,
        text: String,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.close_popup(window, cx);
        let route = self.network_route(cx);
        let agent = match route.agent(service::LIMIT) {
            Ok(agent) => agent,
            Err(reason) => {
                drop(window.prompt(
                    PromptLevel::Warning,
                    crate::locale::t("Could not translate the selection"),
                    Some(&reason),
                    &[crate::locale::t("OK")],
                    cx,
                ));
                return;
            }
        };
        let proxied = route != crate::app::proxy::AppRoute::Direct;
        let (code, language) = self.translation_target();
        let text: String = text.chars().take(LIMIT).collect();
        let request = cx.background_spawn(async move {
            service::translate(&agent, proxied, code, vec![(0, text)])
        });
        cx.spawn_in(window, async move |view, cx| {
            let result = request.await;
            let _ = view.update_in(cx, |_, window, cx| {
                let (title, detail, buttons): (String, String, &[&str]) = match result {
                    Ok(mut batch) => (
                        crate::locale::phrase("Translation into {}", &[&language]),
                        batch.pop().map(|(_, text)| text).unwrap_or_default(),
                        &[crate::locale::t("Close"), crate::locale::t("Copy")],
                    ),
                    Err(error) => (
                        crate::locale::t("Could not translate the selection").into(),
                        error,
                        &[crate::locale::t("OK")],
                    ),
                };
                let answer = window.prompt(PromptLevel::Info, &title, Some(&detail), buttons, cx);
                let copy = buttons.len() == 2;
                cx.spawn(async move |_, cx| {
                    if copy && answer.await.is_ok_and(|choice| choice == 1) {
                        let _ = cx.update(|cx| {
                            cx.write_to_clipboard(ClipboardItem::new_string(detail));
                        });
                    }
                })
                .detach();
            });
        })
        .detach();
    }
}
