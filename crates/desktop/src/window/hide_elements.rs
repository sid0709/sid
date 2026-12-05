//! Hide Element in the page menu: the element under the menu goes, and stays gone on later
//! visits to the site, until Show Hidden Elements brings the site's elements back.

use std::time::Duration;

use browser_core::{NavigationCommand, TabId};
use engine_cef::{PageInteraction as Request, PageRequest};
use gpui::{Context, Window};

use super::{BrowserWindow, page_interaction::PageInteraction};

fn host(address: &str) -> Option<String> {
    url::Url::parse(address)
        .ok()
        .filter(|url| matches!(url.scheme(), "http" | "https"))?
        .host_str()
        .map(str::to_ascii_lowercase)
}

impl BrowserWindow {
    /// Whether the site of a tab's page has hidden elements to show again.
    pub(crate) fn has_hidden_elements(&self, address: &str) -> bool {
        host(address).is_some_and(|host| {
            self.profile
                .site_preferences
                .hidden_elements
                .contains_key(&host)
        })
    }

    pub(crate) fn hide_element_at(
        &mut self,
        tab: TabId,
        x: i32,
        y: i32,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let Some(address) = self
            .tabs
            .iter()
            .find(|item| item.id == tab)
            .map(|item| item.address.clone())
        else {
            return;
        };
        let (Some(host), Ok(origin)) = (
            host(&address),
            url::Url::parse(&address).map(|url| url.origin().ascii_serialization()),
        ) else {
            return;
        };
        self.close_popup(window, cx);
        let page = PageInteraction {
            view: cx.entity().downgrade(),
            tab,
            address,
        };
        cx.spawn_in(window, async move |_, cx| {
            let Ok(world) = page.world(cx).await else {
                return;
            };
            let Ok(reply) = page
                .request(
                    PageRequest::Interact(Request::PickElement {
                        world,
                        origin,
                        x,
                        y,
                    }),
                    Duration::from_secs(4),
                    cx,
                )
                .await
            else {
                return;
            };
            let Some(selector) = reply
                .pointer("/result/value")
                .and_then(serde_json::Value::as_str)
                .map(str::to_owned)
            else {
                return;
            };
            let _ = page.view.update(cx, |browser, cx| {
                if browser
                    .profile
                    .site_preferences
                    .hide_element(&host, &selector)
                {
                    browser
                        .engine
                        .set_site_preferences(&browser.profile.site_preferences);
                    browser.save_profile();
                }
                cx.notify();
            });
        })
        .detach();
    }

    /// Brings back every element hidden on the tab's site, reloading the page.
    pub(crate) fn show_hidden_elements(&mut self, tab: TabId, cx: &mut Context<Self>) {
        let Some(host) = self
            .tabs
            .iter()
            .find(|item| item.id == tab)
            .and_then(|item| host(&item.address))
        else {
            return;
        };
        if self.profile.site_preferences.show_hidden(&host) {
            self.engine
                .set_site_preferences(&self.profile.site_preferences);
            self.save_profile();
            self.engine.command(tab, NavigationCommand::Reload);
        }
        cx.notify();
    }
}
