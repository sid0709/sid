mod descriptor;

use std::time::Duration;

use browser_core::{InactiveSearch, TabId};
use engine_cef::PageRequest;
use gpui::{AppContext as _, Context, Window};
use serde_json::Value;

use super::{BrowserWindow, page_interaction::PageInteraction};

impl BrowserWindow {
    pub(super) fn site_search_shortcut(
        &mut self,
        _: &crate::address_bar::SiteSearchShortcut,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        use gpui::Focusable as _;

        let address = self.address.read(cx);
        let keyword = address.text();
        if address.focus_handle(cx).is_focused(window)
            && (matches!(keyword, "@tabs" | "@bookmarks" | "@history")
                || self
                    .profile
                    .preferences
                    .site_searches()
                    .iter()
                    .any(|search| search.keyword.eq_ignore_ascii_case(keyword)))
        {
            let text = format!("{keyword} ");
            self.address
                .update(cx, |address, cx| address.set_text(text, cx));
        } else {
            cx.propagate();
        }
    }

    pub(super) fn discover_search(&self, id: TabId, window: &mut Window, cx: &mut Context<Self>) {
        let Some(tab) = self.tabs.active().filter(|tab| tab.id == id) else {
            return;
        };
        if self.profile_id.is_none()
            || self.uses_proxy(cx)
            || !self
                .profile
                .preferences
                .wants_search_discovery(&tab.address)
        {
            return;
        }
        let address = tab.address.clone();
        cx.spawn_in(window, async move |view, cx| {
            let page = PageInteraction {
                view,
                tab: id,
                address,
            };
            let Ok(result) = page
                .request(PageRequest::SearchDescription, Duration::from_secs(3), cx)
                .await
            else {
                return;
            };
            let result = &result["result"]["value"];
            let Some(candidate) = candidate(&page.address, result) else {
                return;
            };
            let _ = page.view.update_in(cx, |browser, _, cx| {
                if page.is_current(browser) && browser.profile.preferences.note_search(candidate) {
                    browser.save_profile();
                    browser.publish_internal_pages(cx);
                }
            });
        })
        .detach();
    }

    pub(in crate::window) fn activate_discovered_search(
        &self,
        entry: InactiveSearch,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let candidate = entry.clone();
        let work = cx.background_spawn(async move { descriptor::fetch(&candidate) });
        cx.spawn_in(window, async move |view, cx| {
            let result = work.await;
            let _ = view.update_in(cx, |browser, _, cx| {
                let status = match result {
                    Ok((name, address))
                        if browser
                            .profile
                            .preferences
                            .activate_search(&entry, &name, &address) =>
                    {
                        browser.save_profile();
                        browser.publish_internal_pages(cx);
                        Ok("Site search activated.")
                    }
                    Ok(_) => Err("The shortcut changed or the site-search list is full."),
                    Err(error) => Err(error),
                };
                browser
                    .internal_pages
                    .status(status.unwrap_or_else(|error| error), status.is_err());
                if browser
                    .tabs
                    .active()
                    .is_some_and(|tab| tab.address.starts_with("sid://settings/search"))
                {
                    browser.command(browser_core::NavigationCommand::Reload);
                }
            });
        })
        .detach();
    }
}

fn candidate(page: &str, value: &Value) -> Option<InactiveSearch> {
    let document = value["page"].as_str()?;
    if url::Url::parse(page).ok()? != url::Url::parse(document).ok()? {
        return None;
    }
    let address = value["href"].as_str()?;
    InactiveSearch::new(page, address, value["name"].as_str().unwrap_or_default())
}
