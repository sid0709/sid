//! The page menu's media items: the video or audio under the menu is played, paused, muted,
//! looped, given its controls or floated, as its own controls would.

use std::time::Duration;

use browser_core::TabId;
use engine_cef::{PageInteraction as Request, PageRequest};
use gpui::{Context, Window};

use super::{BrowserWindow, page_interaction::PageInteraction};

impl BrowserWindow {
    pub(crate) fn control_media(
        &mut self,
        tab: TabId,
        x: i32,
        y: i32,
        action: &'static str,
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
        let Ok(origin) = url::Url::parse(&address).map(|url| url.origin().ascii_serialization())
        else {
            return;
        };
        let page = PageInteraction {
            view: cx.entity().downgrade(),
            tab,
            address,
        };
        cx.spawn_in(window, async move |_, cx| {
            let Ok(world) = page.world(cx).await else {
                return;
            };
            let _ = page
                .request(
                    PageRequest::Interact(Request::Media {
                        world,
                        origin,
                        x,
                        y,
                        action,
                    }),
                    Duration::from_secs(4),
                    cx,
                )
                .await;
        })
        .detach();
    }
}
