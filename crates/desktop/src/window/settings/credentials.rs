use gpui::{AppContext as _, Context, Window};

use crate::{
    sidebar::settings::{Change, update_credentials},
    window::BrowserWindow,
};

impl BrowserWindow {
    pub(super) fn update_agent_credentials(
        &self,
        change: Change,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let inspect = matches!(change, Change::Inspect);
        let path = crate::app::agent_config_path(cx);
        let work = cx.background_spawn(async move { update_credentials(&path, change) });
        cx.spawn_in(window, async move |view, cx| {
            let result = work.await;
            let _ = view.update_in(cx, |browser, _, _| {
                match result {
                    Ok(status) => {
                        browser.internal_pages.agent_credentials(status);
                        if !inspect {
                            browser
                                .internal_pages
                                .status("Model key settings updated.", false);
                        }
                    }
                    Err(error) => browser.internal_pages.status(error, true),
                }
                browser.refresh_settings_page();
            });
        })
        .detach();
    }
}
