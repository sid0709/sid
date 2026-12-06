use std::{
    sync::mpsc::TryRecvError,
    time::{Duration, Instant, SystemTime, UNIX_EPOCH},
};

use browser_core::TabId;
use gpui::{AppContext as _, Context, Timer, Window};

use crate::history_index::{HistoryIndex, VisitText, eligible_host};

use super::BrowserWindow;

impl BrowserWindow {
    pub(crate) fn history_index(&self) -> Option<HistoryIndex> {
        if self.kind.is_private() {
            return None;
        }
        self.disk.as_ref()?.history_index()
    }

    pub(super) fn capture_history_text(
        &mut self,
        id: TabId,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let Some(index) = self.history_index() else {
            return;
        };
        let Some(tab) = self.tabs.iter().find(|tab| tab.id == id) else {
            return;
        };
        let preferences = &self.profile.preferences.history_text;
        if eligible_host(&tab.address, preferences).is_none() || tab.renderer_exit.is_some() {
            return;
        }
        let generation = index.generation();
        let address = tab.address.clone();
        let at = now();
        self.history_text_tasks.insert(
            id,
            cx.spawn_in(window, async move |view, cx| {
                Timer::after(Duration::from_secs(10)).await;
                if index.generation() != generation {
                    return;
                }
                let read = view.update_in(cx, |browser, _, _| {
                    if !browser.history_page_is_current(id, &address) {
                        return None;
                    }
                    let source = super::context_page::READABILITY;
                    let extract = include_str!("context_page/history_text.js");
                    let script = format!("(() => {{\n{source}\n{extract}\n}})()");
                    browser.engine.history_text(id, &address, &script)
                });
                let Ok(Some(read)) = read else { return };
                let deadline = Instant::now() + Duration::from_secs(5);
                let text = loop {
                    match read.try_recv() {
                        Ok(text) => break text,
                        Err(TryRecvError::Empty) if Instant::now() < deadline => {
                            Timer::after(Duration::from_millis(25)).await;
                        }
                        _ => return,
                    }
                };
                if text.is_empty() || index.generation() != generation {
                    return;
                }
                let details = view.update_in(cx, |browser, _, _| {
                    let tab = browser.tabs.iter().find(|tab| tab.id == id)?;
                    browser.history_page_is_current(id, &address).then(|| {
                        (
                            tab.label().to_owned(),
                            browser.profile.preferences.history_text.clone(),
                        )
                    })
                });
                let Ok(Some((title, preferences))) = details else {
                    return;
                };
                let visit = VisitText {
                    address,
                    title,
                    text,
                    at,
                };
                cx.background_spawn(async move {
                    if let Err(error) = index.insert(visit, &preferences, generation) {
                        eprintln!(
                            "Sid: history text could not be indexed: {}",
                            error
                                .sqlite_error_code()
                                .map_or("database error".into(), |code| format!("{code:?}"))
                        );
                    }
                })
                .detach();
            }),
        );
    }

    fn history_page_is_current(&self, id: TabId, address: &str) -> bool {
        !self.kind.is_private()
            && eligible_host(address, &self.profile.preferences.history_text).is_some()
            && self.tabs.iter().any(|tab| {
                tab.id == id
                    && tab.address == address
                    && !tab.navigation.loading
                    && tab.renderer_exit.is_none()
            })
    }

    pub(super) fn prune_history_index(&self, changed: bool, cx: &mut Context<Self>) {
        if let Some(index) = self
            .history_index()
            .filter(|index| index.needs_retention_cleanup(now()) || (changed && index.size() > 0))
        {
            let excluded = self.profile.preferences.history_text.excluded_hosts.clone();
            cx.background_spawn(async move {
                let _ = index.clean(None, Some(&excluded), now());
            })
            .detach();
        }
    }

    pub(super) fn clear_history_index(
        &mut self,
        since: Option<u64>,
        announce: bool,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let Some(index) = self.history_index() else {
            return;
        };
        index.cancel_pending();
        self.history_text_tasks.clear();
        if index.size() == 0 && !announce {
            return;
        }
        let clean = cx.background_spawn(async move { index.clean(since, None, now()).is_ok() });
        cx.spawn_in(window, async move |view, cx| {
            let ok = clean.await;
            let _ = view.update_in(cx, |browser, _, cx| {
                if announce || !ok {
                    browser.internal_pages.status(
                        if ok {
                            "Page text index cleared."
                        } else {
                            "Could not clear the page text index."
                        },
                        !ok,
                    );
                }
                browser.publish_internal_pages(cx);
                browser.refresh_settings_page();
                cx.notify();
            });
        })
        .detach();
    }
}

pub(crate) fn now() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |time| time.as_secs())
}
