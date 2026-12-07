use std::time::Duration;

use gpui::{Context, PromptLevel, Window};

use super::{BrowserWindow, PageInteraction, Selection};

impl BrowserWindow {
    pub(super) fn ask_lasso_picture(
        &mut self,
        mut selection: Selection,
        title: String,
        prompt: String,
        copy: bool,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let Some(clip) = selection.clip.take() else {
            return;
        };
        let Some(tab) = self.tabs.active() else {
            return;
        };
        let (tab, address) = (tab.id, tab.address.clone());
        self.close_popup(window, cx);
        cx.spawn_in(window, async move |view, cx| {
            let page = PageInteraction { view, tab, address };
            let result = page
                .request(clip.request(), Duration::from_secs(5), cx)
                .await;
            let _ = page.view.update_in(cx, |browser, window, cx| {
                if !page.is_current(browser) {
                    return;
                }
                let image = result
                    .as_ref()
                    .ok()
                    .and_then(|value| value["data"].as_str())
                    .filter(|data| !data.is_empty() && data.len() <= 4 * 1024 * 1024)
                    .map(|data| format!("data:image/jpeg;base64,{data}"));
                if image.is_some() || !selection.text.is_empty() {
                    browser.ask_lasso_selection(
                        title,
                        prompt,
                        true,
                        selection.text,
                        image,
                        copy,
                        window,
                        cx,
                    );
                } else {
                    drop(window.prompt(
                        PromptLevel::Info,
                        crate::locale::t("Could not capture the selected area"),
                        None,
                        &[crate::locale::t("OK")],
                        cx,
                    ));
                }
            });
        })
        .detach();
    }
}
