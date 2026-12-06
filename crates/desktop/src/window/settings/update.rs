use gpui::{AppContext as _, Context, PromptLevel, Window};

use crate::{
    app::request_quit,
    update::{self, Available},
    window::BrowserWindow,
};

impl BrowserWindow {
    pub(super) fn check_release(&self, window: &mut Window, cx: &mut Context<Self>) {
        let check = cx.background_spawn(async { update::check() });
        cx.spawn_in(window, async move |view, cx| {
            let result = check.await;
            let prompt = view
                .update_in(cx, |browser, window, cx| match result {
                    Ok(Some(update)) => {
                        crate::app::updates::answered(Some(&update.version), cx);
                        browser
                            .internal_pages
                            .set_update(crate::app::updates::notice(cx));
                        browser.refresh_settings_page();
                        let message = format!("Sid {} is available.", update.version);
                        let buttons: &[&str] = if update.can_install() {
                            &["Close", "Install update", "Open releases"]
                        } else {
                            &["Close", "Open releases"]
                        };
                        let answer = window.prompt(PromptLevel::Info, &message, None, buttons, cx);
                        Some((update, answer))
                    }
                    Ok(None) => {
                        crate::app::updates::answered(None, cx);
                        browser
                            .internal_pages
                            .set_update(crate::app::updates::notice(cx));
                        browser
                            .internal_pages
                            .status("No newer published Sid release was found.", false);
                        browser.refresh_settings_page();
                        None
                    }
                    Err(error) => {
                        browser.internal_pages.status(error, true);
                        browser.refresh_settings_page();
                        None
                    }
                })
                .ok()
                .flatten();
            let Some((update, answer)) = prompt else {
                return;
            };
            let can_install = update.can_install();
            let answer = answer.await;
            if can_install && answer == Ok(1) {
                let _ = view.update_in(cx, |browser, window, cx| {
                    browser.install_release(update, window, cx)
                });
            } else if answer == Ok(if can_install { 2 } else { 1 }) {
                let _ = view.update_in(cx, |browser, window, cx| {
                    browser.open_url(update::RELEASES_PAGE.into(), true, window, cx)
                });
            }
        })
        .detach();
    }

    /// Asks, then restarts into the copy the last update kept beside this one. That copy takes
    /// this one's place and this one is deleted; settings and data stay where they are.
    pub(super) fn go_back_release(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(previous) = update::previous_copy() else {
            self.internal_pages
                .status("There is no earlier copy of Sid to go back to.", true);
            self.refresh_settings_page();
            return;
        };
        let answer = window.prompt(
            PromptLevel::Warning,
            &format!("Go back to Sid {}?", previous.version()),
            Some(
                "Sid restarts into the earlier copy and this version is deleted. Your settings, bookmarks and history stay, though anything a newer version added may be ignored.",
            ),
            &["Cancel", "Go back"],
            cx,
        );
        cx.spawn_in(window, async move |view, cx| {
            if answer.await != Ok(1) {
                return;
            }
            // Checking the kept copy (macOS verifies its code signature) takes a moment.
            let result = cx
                .background_spawn(async move { update::roll_back_on_exit(&previous) })
                .await;
            let _ = view.update_in(cx, |browser, _, cx| match result {
                Ok(()) => request_quit(cx),
                Err(error) => {
                    browser.internal_pages.status(error, true);
                    browser.refresh_settings_page();
                }
            });
        })
        .detach();
    }

    /// Downloads and verifies the release, then offers to restart into it.
    fn install_release(&self, update: Available, window: &mut Window, cx: &mut Context<Self>) {
        let version = update.version.to_string();
        self.internal_pages
            .status(format!("Downloading Sid {version}…"), false);
        self.refresh_settings_page();
        let download = cx.background_spawn(async move { update::download(&update) });
        cx.spawn_in(window, async move |view, cx| {
            let result = download.await;
            let prompt = view
                .update_in(cx, |browser, window, cx| match result {
                    Ok(staged) => {
                        let message = format!("Sid {version} is ready to install.");
                        browser.internal_pages.status(message.clone(), false);
                        browser.refresh_settings_page();
                        let answer = window.prompt(
                            PromptLevel::Info,
                            &message,
                            None,
                            &["Later", "Restart Sid"],
                            cx,
                        );
                        Some((staged, answer))
                    }
                    Err(error) => {
                        browser.internal_pages.status(error, true);
                        browser.refresh_settings_page();
                        None
                    }
                })
                .ok()
                .flatten();
            let Some((staged, answer)) = prompt else {
                return;
            };
            if answer.await == Ok(1) {
                let _ = view.update_in(cx, |browser, _, cx| {
                    match update::install_on_exit(&staged) {
                        Ok(()) => request_quit(cx),
                        Err(error) => {
                            browser.internal_pages.status(error, true);
                            browser.refresh_settings_page();
                        }
                    }
                });
            }
        })
        .detach();
    }
}
