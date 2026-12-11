//! The bar that says remote debugging is on, over whatever the window shows.

use gpui::{AnyElement, Div, IntoElement, div, prelude::*, px, rgb};

pub(super) fn with_debugging_banner(content: impl IntoElement) -> AnyElement {
    let Some(banner) = debugging_banner() else {
        return content.into_any_element();
    };
    div()
        .size_full()
        .flex()
        .flex_col()
        .child(banner)
        .child(div().flex_1().min_h_0().child(content))
        .into_any_element()
}

pub(super) fn debugging_banner() -> Option<Div> {
    browser_core::remote_debugging_port()?;
    Some(
        div()
            .flex_shrink_0()
            .px(px(12.))
            .py(px(4.))
            .text_size(px(12.))
            .text_color(rgb(0x513700))
            .bg(rgb(0xffe4a5))
            .child(crate::locale::t(
                "Remote debugging is on. Programs on this computer can control Sid.",
            )),
    )
}
