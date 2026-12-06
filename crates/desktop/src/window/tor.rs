//! The bar of a Tor window: where Tor stands, and in plain words that the window is not Tor
//! Browser. It stays as long as the window does.

use gpui::{Context, Div, div, prelude::*, px, rgb};

use super::BrowserWindow;
use crate::{
    app::{
        WindowProfile,
        tor::{self, Status},
    },
    lively::Palette,
    locale::{phrase, t},
};

impl BrowserWindow {
    pub(super) fn tor_bar(&self, palette: Palette, cx: &Context<Self>) -> Option<Div> {
        if !matches!(self.kind, WindowProfile::Tor) {
            return None;
        }
        let view = tor::published();
        let failed = matches!(view.status, Status::Failed(_));
        let status = match &view.status {
            Status::Off | Status::Starting => t("Starting Tor…").to_owned(),
            Status::Connecting { percent, .. } => phrase("Connecting to Tor… {}%", &[percent]),
            Status::Ready => t("Connected to Tor.").to_owned(),
            Status::Failed(_) => t("Tor stopped.").to_owned(),
        };
        let details = crate::toolbar::round_button("tor-details", 24., palette, true)
            .px(px(12.))
            .w_auto()
            .child(t("Details"))
            .on_click(cx.listener(|browser, _, window, cx| {
                browser.open_builtin("sid://settings/tor", window, cx);
            }));
        let again = failed.then(|| {
            crate::toolbar::round_button("tor-retry", 24., palette, false)
                .px(px(12.))
                .w_auto()
                .bg(rgb(crate::lively::ACCENT))
                .text_color(rgb(0xffffff))
                .child(t("Try again"))
                .on_click(cx.listener(|_, _, _, cx| {
                    crate::app::tor::act(crate::app::tor::Action::Retry, cx);
                }))
        });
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
                .child(div().flex_none().font_weight(gpui::FontWeight::SEMIBOLD).child(status))
                .child(
                    div()
                        .flex_1()
                        .min_w_0()
                        .truncate()
                        .child(t("This is not Tor Browser: it does not hide that it is Sid or what your browser reveals about itself.")),
                )
                .children(again)
                .child(details),
        )
    }
}
