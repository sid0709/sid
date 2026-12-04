use std::{
    sync::mpsc,
    time::{Duration, Instant},
};

use browser_core::{LassoHotkey, TabId, site_origin};
use engine_cef::{PageInteraction as Request, PageRequest};
use gpui::{Context, Task, Window};

use super::{BrowserWindow, PageInteraction};

#[derive(Default)]
pub(in crate::window) struct LiveWatch {
    key: Option<WatchKey>,
    world: Option<i64>,
    task: Option<Task<()>>,
    retry_after: Option<Instant>,
}

#[derive(Clone, PartialEq, Eq)]
struct WatchKey {
    tab: TabId,
    address: String,
    text: bool,
    hotkey: LassoHotkey,
}

impl BrowserWindow {
    pub(in crate::window) fn sync_lasso_watch(
        &mut self,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let enabled = &self.profile.preferences.lasso;
        let hotkey = if enabled.area {
            enabled.hotkey
        } else {
            LassoHotkey::Off
        };
        let target = self
            .tabs
            .active()
            .filter(|tab| {
                !self.kind.is_private()
                    && !self.full_agent
                    && !self.sidebar.working()
                    && self.popup.is_none()
                    && window.is_window_active()
                    && !tab.navigation.loading
                    && !self
                        .lasso_selecting
                        .as_ref()
                        .is_some_and(|(id, address)| *id == tab.id && *address == tab.address)
                    && site_origin(&tab.address).is_some()
                    && (enabled.selection || hotkey != LassoHotkey::Off)
            })
            .map(|tab| WatchKey {
                tab: tab.id,
                address: tab.address.clone(),
                text: enabled.selection,
                hotkey,
            });

        if self.lasso_watch.key == target {
            return;
        }
        self.stop_lasso_watch();
        let Some(key) = target else { return };
        if self
            .lasso_watch
            .retry_after
            .is_some_and(|retry| Instant::now() < retry)
        {
            return;
        }
        self.lasso_watch.key = Some(key.clone());
        self.lasso_watch.task = Some(cx.spawn_in(window, async move |view, cx| {
            let page = PageInteraction {
                view,
                tab: key.tab,
                address: key.address.clone(),
            };
            let result = watch(&page, &key, cx).await;
            let _ = page.view.update_in(cx, |browser, window, cx| {
                if browser.lasso_watch.key.as_ref() != Some(&key) {
                    return;
                }
                browser.lasso_watch.key = None;
                browser.lasso_watch.world = None;
                browser.lasso_watch.retry_after = result
                    .is_err()
                    .then(|| Instant::now() + Duration::from_secs(1));
                if page.is_current(browser) && window.is_window_active() {
                    if let Ok(Some(event)) = result {
                        match event {
                            Gesture::Area => browser.select_for_agent(true, window, cx),
                            Gesture::Text(text) => browser.show_lasso_actions(
                                super::Selection::text(&text),
                                window,
                                cx,
                            ),
                        }
                    }
                }
            });
        }));
    }

    fn stop_lasso_watch(&mut self) {
        self.lasso_watch.task = None;
        if let (Some(key), Some(world)) =
            (self.lasso_watch.key.take(), self.lasso_watch.world.take())
        {
            let (send, _) = mpsc::channel();
            self.engine.agent_request(
                key.tab,
                PageRequest::Interact(Request::StopLassoWatch { world }),
                send,
            );
        }
    }
}

enum Gesture {
    Area,
    Text(String),
}

async fn watch(
    page: &PageInteraction,
    key: &WatchKey,
    cx: &mut gpui::AsyncWindowContext,
) -> Result<Option<Gesture>, String> {
    let world = page.world(cx).await?;
    let accepted = page
        .view
        .update_in(cx, |browser, _, _| {
            if browser.lasso_watch.key.as_ref() != Some(key) {
                return false;
            }
            browser.lasso_watch.world = Some(world);
            true
        })
        .map_err(|error| error.to_string())?;
    if !accepted {
        return Ok(None);
    }
    let origin = site_origin(&key.address).ok_or("Lasso requires a web page.")?;
    let response = page
        .request(
            PageRequest::Interact(Request::WatchLasso {
                world,
                origin,
                hotkey: key.hotkey.key(),
                text: key.text,
            }),
            Duration::from_secs(22),
            cx,
        )
        .await?;
    let gesture = &response["result"]["value"];
    Ok(match gesture["kind"].as_str() {
        Some("area") => Some(Gesture::Area),
        Some("text") => gesture["text"]
            .as_str()
            .map(|text| Gesture::Text(text.into())),
        _ => None,
    })
}
