use std::{
    sync::mpsc::{self, TryRecvError},
    time::{Duration, Instant},
};

use browser_core::TabId;
use engine_cef::{PageRequest, TranslationRequest};
use gpui::{AppContext as _, AsyncWindowContext, PromptLevel, Timer, WeakEntity};
use serde_json::Value;

use super::{BrowserWindow, service};
use crate::app::proxy::AppRoute;

pub(super) struct TranslationJob {
    pub(super) view: WeakEntity<BrowserWindow>,
    pub(super) tab: TabId,
    pub(super) run: u64,
}

impl TranslationJob {
    pub(super) async fn run(self, language: &'static str, cx: &mut AsyncWindowContext) {
        if let Err(error) = self.translate(language, cx).await {
            let _ = self.view.update_in(cx, |browser, window, cx| {
                if self.current(browser) {
                    browser.forget_translation(self.tab);
                    if browser.tabs.active().is_some_and(|tab| tab.id == self.tab) {
                        drop(window.prompt(
                            PromptLevel::Warning,
                            crate::locale::t("Could not translate the page"),
                            Some(&error),
                            &[crate::locale::t("OK")],
                            cx,
                        ));
                    }
                    cx.notify();
                }
            });
        }
    }

    async fn translate(
        &self,
        language: &'static str,
        cx: &mut AsyncWindowContext,
    ) -> Result<(), String> {
        let frame = self.request(PageRequest::Frame, cx).await?;
        let frame = frame
            .pointer("/frameTree/frame/id")
            .and_then(Value::as_str)
            .ok_or("The page is unavailable.")?;
        let context = self
            .request(
                PageRequest::Translation(TranslationRequest::World(frame.into())),
                cx,
            )
            .await?;
        let world = context["executionContextId"]
            .as_i64()
            .ok_or("The translation context is unavailable.")?;
        self.view
            .update_in(cx, |browser, _, _| {
                if let Some(state) = browser
                    .translation
                    .pages
                    .get_mut(&self.tab)
                    .filter(|state| state.run == self.run)
                {
                    state.world = Some(world);
                }
            })
            .map_err(|error| error.to_string())?;
        if self
            .request(
                PageRequest::Translation(TranslationRequest::Start(world)),
                cx,
            )
            .await?
            .pointer("/result/value")
            .and_then(Value::as_bool)
            != Some(true)
        {
            return Err("The page has no translatable document.".into());
        }

        let mut agent: Option<(AppRoute, ureq::Agent)> = None;
        loop {
            let result = self
                .request(
                    PageRequest::Translation(TranslationRequest::Batch(world)),
                    cx,
                )
                .await?;
            let batch: service::Batch = serde_json::from_value(result["result"]["value"].clone())
                .map_err(|error| error.to_string())?;
            if batch.is_empty() {
                Timer::after(Duration::from_millis(850)).await;
                continue;
            }
            // Asked again for every batch: a proxy given to the profile meanwhile takes the rest.
            let route = self.route(cx)?;
            let current = match &agent {
                Some((used, current)) if *used == route => current.clone(),
                _ => agent
                    .insert((route, route.agent(service::LIMIT)?))
                    .1
                    .clone(),
            };
            let proxied = route != AppRoute::Direct;
            let result = cx
                .background_spawn(
                    async move { service::translate(&current, proxied, language, batch) },
                )
                .await?;
            self.request(
                PageRequest::Translation(TranslationRequest::Apply(world, result)),
                cx,
            )
            .await?;
        }
    }

    /// The way out the window's pages take now.
    fn route(&self, cx: &mut AsyncWindowContext) -> Result<AppRoute, String> {
        self.view
            .update_in(cx, |browser, _, cx| browser.network_route(cx))
            .map_err(|_| "The translation was closed.".to_owned())
    }

    fn current(&self, browser: &BrowserWindow) -> bool {
        browser
            .translation
            .pages
            .get(&self.tab)
            .is_some_and(|state| state.run == self.run)
    }

    async fn request(
        &self,
        request: PageRequest,
        cx: &mut AsyncWindowContext,
    ) -> Result<Value, String> {
        let (sender, reply) = mpsc::channel();
        self.view
            .update_in(cx, |browser, _, _| {
                self.current(browser)
                    .then(|| browser.engine.agent_request(self.tab, request, sender))
            })
            .ok()
            .flatten()
            .ok_or("The translation was closed.")?;
        let deadline = Instant::now() + Duration::from_secs(6);
        loop {
            match reply.try_recv() {
                Ok(result) => return result,
                Err(TryRecvError::Empty) if Instant::now() < deadline => {
                    Timer::after(Duration::from_millis(20)).await;
                }
                _ => return Err("The browser page did not respond.".into()),
            }
        }
    }
}
