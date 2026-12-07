mod job;
mod selection;
mod service;

use std::{collections::HashMap, sync::mpsc};

use browser_core::TabId;
use engine_cef::{PageRequest, TranslationRequest};
use gpui::{Context, PromptLevel, Window};

use super::BrowserWindow;

#[derive(Default)]
pub(super) struct Translations {
    next: u64,
    pages: HashMap<TabId, Translation>,
}

struct Translation {
    run: u64,
    world: Option<i64>,
}

impl BrowserWindow {
    pub(crate) fn translation_target(&self) -> (&'static str, &'static str) {
        browser_core::translation_language(&self.profile.preferences.web.translation_target)
            .unwrap_or(("ko", "Korean"))
    }

    pub(crate) fn can_translate(&self) -> bool {
        self.profile.preferences.web.page_translation
            && self
                .tabs
                .active()
                .is_some_and(|tab| crate::window::context_tabs::site(&tab.address).is_some())
    }

    pub(crate) fn is_translating(&self) -> bool {
        self.tabs
            .active()
            .is_some_and(|tab| self.translation.pages.contains_key(&tab.id))
    }

    pub(crate) fn translate_page(
        &mut self,
        language: &'static str,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let Some(tab) = self
            .tabs
            .active()
            .filter(|_| self.can_translate())
            .map(|tab| tab.id)
        else {
            return;
        };
        self.forget_translation(tab);
        self.close_popup(window, cx);
        // The page's text goes out the way its pages do, and not at all when that is closed.
        if let Some(reason) = self.network_route(cx).refusal() {
            drop(window.prompt(
                PromptLevel::Warning,
                crate::locale::t("Could not translate the page"),
                Some(reason),
                &[crate::locale::t("OK")],
                cx,
            ));
            return;
        }
        self.translation.next += 1;
        let run = self.translation.next;
        self.translation
            .pages
            .insert(tab, Translation { run, world: None });
        cx.spawn_in(window, async move |view, cx| {
            job::TranslationJob { view, tab, run }
                .run(language, cx)
                .await;
        })
        .detach();
    }

    pub(crate) fn restore_original_page(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if let Some(tab) = self.tabs.active() {
            self.forget_translation(tab.id);
        }
        self.close_popup(window, cx);
    }

    pub(super) fn forget_translation(&mut self, tab: TabId) {
        if let Some(Translation {
            world: Some(world), ..
        }) = self.translation.pages.remove(&tab)
        {
            let (reply, _) = mpsc::channel();
            self.engine.agent_request(
                tab,
                PageRequest::Translation(TranslationRequest::Restore(world)),
                reply,
            );
        }
    }
}
