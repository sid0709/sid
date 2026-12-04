use gpui::{AppContext as _, Context, Div, Window, div, prelude::*, px, rgb};

use super::BrowserWindow;
use crate::{app::default_browser, lively::Palette};

impl BrowserWindow {
    pub(super) fn refresh_default_browser(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.profile_id.is_none() || self.default_browser_check {
            return;
        }
        self.default_browser_check = true;
        let status = cx.background_spawn(async { default_browser::is_default() });
        cx.spawn_in(window, async move |view, cx| {
            let status = status.await;
            let _ = view.update_in(cx, |browser, _, cx| {
                browser.default_browser_check = false;
                if browser.default_browser_status == status {
                    return;
                }
                browser.default_browser_status = status;
                browser.internal_pages.set_default_browser(status);
                if browser
                    .tabs
                    .active()
                    .is_some_and(|tab| tab.address.starts_with("sid://settings/defaultBrowser"))
                {
                    browser.command(browser_core::NavigationCommand::Reload);
                }
                cx.notify();
            });
        })
        .detach();
    }

    pub(in crate::window) fn make_default_browser(
        &mut self,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        #[cfg(target_os = "macos")]
        {
            let request = cx.register_url_scheme("http");
            cx.spawn_in(window, async move |view, cx| {
                if request.await.is_err() {
                    let _ = view.update_in(cx, |_, _, cx| {
                        cx.open_url(
                            "x-apple.systempreferences:com.apple.Desktop-Settings.extension",
                        );
                    });
                    return;
                }
                let request = view.update_in(cx, |_, _, cx| cx.register_url_scheme("https"));
                if let Ok(request) = request {
                    let _ = request.await;
                }
                let _ = view.update_in(cx, |browser, window, cx| {
                    browser.refresh_default_browser(window, cx)
                });
            })
            .detach();
        }
        #[cfg(any(target_os = "windows", target_os = "linux"))]
        {
            let register = cx.background_spawn(async { default_browser::register() });
            cx.spawn_in(window, async move |view, cx| {
                let result = register.await;
                let _ = view.update_in(cx, |browser, window, cx| match result {
                    Ok(()) => {
                        #[cfg(target_os = "windows")]
                        cx.open_url("ms-settings:defaultapps?registeredAppUser=Sid");
                        browser.refresh_default_browser(window, cx);
                    }
                    Err(error) => {
                        browser.internal_pages.status(error.to_string(), true);
                        browser.refresh_settings_page();
                    }
                });
            })
            .detach();
        }
    }

    pub(super) fn default_browser_bar(&self, palette: Palette, cx: &Context<Self>) -> Option<Div> {
        if self.default_browser_status != Some(false)
            || self.profile.preferences.default_browser_dismissed
            || self.full_agent
        {
            return None;
        }
        Some(
            div()
                .mx(px(8.))
                .mb(px(4.))
                .rounded(px(8.))
                .h(px(36.))
                .px(px(12.))
                .flex()
                .gap(px(8.))
                .items_center()
                .bg(rgb(palette.plate))
                .child(
                    div()
                        .flex_1()
                        .min_w_0()
                        .truncate()
                        .child("Sid isn’t your default browser."),
                )
                .child(
                    crate::toolbar::round_button("make-default-browser", 24., palette, false)
                        .w(px(100.))
                        .bg(rgb(crate::lively::ACCENT))
                        .text_color(rgb(0xffffff))
                        .child("Make Default")
                        .on_click(
                            cx.listener(|view, _, window, cx| {
                                view.make_default_browser(window, cx)
                            }),
                        ),
                )
                .child(
                    crate::toolbar::round_button("dismiss-default-browser", 24., palette, true)
                        .w(px(118.))
                        .child("Don’t Ask Again")
                        .on_click(cx.listener(|view, _, _, cx| {
                            view.profile.preferences.default_browser_dismissed = true;
                            view.save_profile();
                            view.publish_internal_pages(cx);
                            cx.notify();
                        })),
                ),
        )
    }
}
