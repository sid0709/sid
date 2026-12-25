mod card;

use design_tokens::{Tokens, prompt, shadow};
use gpui::{AppContext as _, Context, Div, Global, Stateful, Window, prelude::*};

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

    /// The card that offers to make Sid the default browser, in the page's bottom right corner: none
    /// where Sid is it already, the person said never to ask, or has passed it over until Sid starts
    /// again.
    pub(crate) fn default_browser_card(
        &self,
        palette: Palette,
        cx: &Context<Self>,
    ) -> Option<Stateful<Div>> {
        let offered = card::offered(
            self.default_browser_status,
            self.profile.preferences.default_browser_dismissed,
            cx.has_global::<PassedOver>(),
        );
        if !offered || self.web_app.is_some() || self.full_agent {
            return None;
        }
        let shadows = shadow(Tokens::of(palette.dark).shadow_pop);
        let cut = self.viewport.capture_card(prompt::RADIUS as i32, &shadows);
        Some(card::card(
            palette,
            cut.into_any_element(),
            card::Presses {
                never: Box::new(cx.listener(|view, _, _, cx| {
                    view.profile.preferences.default_browser_dismissed = true;
                    view.save_profile();
                    view.publish_internal_pages(cx);
                    cx.notify();
                })),
                make: Box::new(cx.listener(|view, _, window, cx| {
                    view.make_default_browser(window, cx);
                    pass_over(cx);
                })),
                close: Box::new(cx.listener(|_, _, _, cx| pass_over(cx))),
            },
        ))
    }
}

/// The card was passed over (its cross, or its button): no window shows it again until Sid starts
/// again.
struct PassedOver;

impl Global for PassedOver {}

fn pass_over(cx: &mut Context<BrowserWindow>) {
    cx.set_global(PassedOver);
    cx.refresh_windows();
}
