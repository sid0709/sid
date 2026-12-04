use std::sync::Arc;

use gpui::{AppContext as _, Context, Window};

use crate::window::BrowserWindow;

impl BrowserWindow {
    pub(super) fn refresh_model_catalog(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.model_catalog_loading {
            return;
        }
        self.model_catalog_loading = true;
        let work = cx.background_spawn(async { crate::model_catalog::fetch() });
        cx.spawn_in(window, async move |view, cx| {
            let result = work.await;
            let _ = view.update_in(cx, |browser, _, _| {
                browser.model_catalog_loading = false;
                let payload = match result {
                    Ok(models) => {
                        let data = serde_json::json!({ "models": &models });
                        browser.internal_pages.set_model_catalog(Arc::new(models));
                        data
                    }
                    Err(message) => serde_json::json!({ "error": message }),
                };
                let script = format!(
                    "if (location.protocol === 'sid:' && location.hostname === 'settings') window.dispatchEvent(new CustomEvent('sid-model-catalog', {{ detail: {payload} }}));"
                );
                for tab in browser.tabs.iter().filter(|tab| tab.address.starts_with("sid://settings")) {
                    browser.engine.run_page_script(tab.id, &script);
                }
            });
        }).detach();
    }
}
