use std::time::Duration;

use engine_cef::{PageInteraction as Request, PageRequest};
use gpui::{Context, PromptLevel, Window};
use serde_json::Value;

use super::{BrowserWindow, page_interaction::PageInteraction};

impl BrowserWindow {
    pub(super) fn select_for_agent(
        &mut self,
        area: bool,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let enabled = &self.profile.preferences.lasso;
        if (area && !enabled.area) || (!area && !enabled.selection) {
            return;
        }
        let Some(tab) = self
            .tabs
            .active()
            .filter(|tab| tab.address.starts_with("http"))
        else {
            return;
        };
        let Some(origin) = browser_core::site_origin(&tab.address) else {
            return;
        };
        let tab_id = tab.id;
        let address = tab.address.clone();
        self.close_popup(window, cx);
        cx.spawn_in(window, async move |view, cx| {
            let page = PageInteraction {
                view,
                tab: tab_id,
                address,
            };
            let result = async {
                let world = page.world(cx).await?;
                page.request(
                    PageRequest::Interact(Request::Select {
                        world,
                        origin,
                        area,
                    }),
                    Duration::from_secs(34),
                    cx,
                )
                .await
            }
            .await;
            let _ = page.view.update_in(cx, |browser, window, cx| {
                if !page.is_current(browser) {
                    return;
                }
                match result {
                    Ok(response) => {
                        let text = response
                            .pointer("/result/value")
                            .and_then(Value::as_str)
                            .unwrap_or("")
                            .trim();
                        if !text.is_empty() {
                            browser.compose_selection(area, text, window, cx);
                        } else if !area {
                            drop(window.prompt(
                                PromptLevel::Info,
                                "Select some text first",
                                None,
                                &["OK"],
                                cx,
                            ));
                        }
                    }
                    Err(error) => drop(window.prompt(
                        PromptLevel::Info,
                        "Could not read the selection",
                        Some(&error),
                        &["OK"],
                        cx,
                    )),
                }
            });
        })
        .detach();
    }

    pub(crate) fn compose_selection(
        &mut self,
        area: bool,
        text: &str,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let prefs = &self.profile.preferences.lasso;
        let prompt = if area {
            &prefs.area_prompt
        } else {
            &prefs.selection_prompt
        };
        let text: String = text.chars().take(7000).collect();
        let draft = format!("{prompt}\n\nSelected text\n{text}");
        self.ask_about_page(window, cx);
        self.sidebar
            .input
            .update(cx, |input, cx| input.set_text(draft, cx));
    }
}
