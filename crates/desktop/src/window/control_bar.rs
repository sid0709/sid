//! The bar every window shows while another program is connected to Sid: who it is, and a
//! Stop button that ends its connection there and then.

use gpui::{Context, Div, div, prelude::*, px, rgb};

use super::BrowserWindow;
use crate::{lively::Palette, locale::t};

impl BrowserWindow {
    pub(super) fn control_bar(&self, palette: Palette, cx: &Context<Self>) -> Option<Div> {
        let hub = cx.try_global::<crate::app::control::ControlHub>()?;
        let connected = hub.connected_programs();
        if connected.is_empty() || self.full_agent {
            return None;
        }
        let words = if crate::locale::is_korean() {
            format!("{}이(가) Sid를 사용하고 있습니다.", connected.join(", "))
        } else {
            format!("{} is using Sid.", connected.join(", "))
        };
        let stop = crate::toolbar::round_button("control-stop", 24., palette, true)
            .px(px(12.))
            .w_auto()
            .child(t("Stop"))
            .on_click(cx.listener(|browser, _, _, cx| {
                cx.global_mut::<crate::app::control::ControlHub>()
                    .stop_all();
                browser.publish_internal_pages(cx);
                cx.refresh_windows();
            }));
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
                .child(crate::icons::icon("bolt", 14., palette.muted))
                .child(div().flex_1().min_w_0().truncate().child(words))
                .child(stop),
        )
    }
}
