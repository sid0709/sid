//! Use as Agent Context, in the tab menu: the words of the chosen tabs go to the agent with
//! the person's next request, as reference, while the run works in the current tab.

use std::time::Duration;

use browser_core::TabId;
use engine_cef::{PageInteraction as Request, PageRequest};
use gpui::{Context, Focusable as _, Window};

use super::{BrowserWindow, page_interaction::PageInteraction};
use crate::sidebar::TabContext;

/// Tabs given at most.
const TABS: usize = 5;

impl BrowserWindow {
    pub(crate) fn use_tabs_as_context(
        &mut self,
        ids: Vec<TabId>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let pages: Vec<(TabId, String)> = ids
            .into_iter()
            .filter_map(|id| {
                let tab = self.tabs.iter().find(|tab| tab.id == id)?;
                browser_core::web_address(&tab.address)?;
                self.engine.has_page(id).then(|| (id, tab.address.clone()))
            })
            .take(TABS)
            .collect();
        self.close_popup(window, cx);
        if pages.is_empty() {
            self.sidebar
                .say("None of those tabs has a loaded web page to read.");
            self.sidebar.open = true;
            cx.notify();
            return;
        }
        cx.spawn_in(window, async move |view, cx| {
            let mut read = Vec::new();
            for (tab, address) in pages {
                let page = PageInteraction {
                    view: view.clone(),
                    tab,
                    address,
                };
                let Ok(world) = page.world(cx).await else {
                    continue;
                };
                let Ok(reply) = page
                    .request(
                        PageRequest::Interact(Request::PageText { world }),
                        Duration::from_secs(4),
                        cx,
                    )
                    .await
                else {
                    continue;
                };
                let value = &reply["result"]["value"];
                let text = value["text"].as_str().unwrap_or_default();
                if text.trim().is_empty() {
                    continue;
                }
                read.push(format!(
                    "Tab “{}” ({}):\n{text}",
                    value["title"].as_str().unwrap_or_default(),
                    value["url"].as_str().unwrap_or_default()
                ));
            }
            let _ = view.update_in(cx, |browser, window, cx| {
                let count = read.len();
                if count == 0 {
                    browser.sidebar.say("The tabs could not be read.");
                } else {
                    browser.sidebar.tab_context = Some(TabContext {
                        count,
                        text: read.join("\n\n"),
                    });
                    browser.sidebar.say(format!(
                        "{count} tab{} will be given to the agent with your next request.",
                        if count == 1 { "" } else { "s" }
                    ));
                }
                browser.sidebar.open = true;
                window.focus(&browser.sidebar.input.read(cx).focus_handle(cx));
                cx.notify();
            });
        })
        .detach();
    }
}
