use gpui::{AppContext as _, Context, Window};

use super::BrowserWindow;

impl BrowserWindow {
    pub(super) fn update_shields(&self, window: &mut Window, cx: &mut Context<Self>) {
        let folder = crate::app::shield_directory(cx);
        let work = cx.background_spawn(async move { engine_cef::shields::refresh(&folder) });
        cx.spawn_in(window, async move |view, cx| {
            let result = work.await;
            let _ = view.update_in(cx, |browser, _, _| {
                match result {
                    Ok(()) => browser
                        .internal_pages
                        .status("Filter lists updated.", false),
                    Err(error) => browser.internal_pages.status(error, true),
                }
                browser.refresh_settings_page();
            });
        })
        .detach();
    }
}
