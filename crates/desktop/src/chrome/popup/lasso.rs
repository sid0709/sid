use gpui::{Context, Div, prelude::*};

use crate::{lively::Palette, window::BrowserWindow};

use super::{body, row};

pub(super) fn panel(browser: &BrowserWindow, palette: Palette, cx: &Context<BrowserWindow>) -> Div {
    body("Lasso", palette)
        .child(
            row("ask-lasso", "sparkle", "Ask Sid…", palette).on_click(
                cx.listener(|view, _, window, cx| view.run_lasso_action(None, window, cx)),
            ),
        )
        .children(browser.lasso_actions().map(|(id, name)| {
            row(
                ("lasso-action", u64::from(id)),
                "document",
                name.to_owned(),
                palette,
            )
            .on_click(
                cx.listener(move |view, _, window, cx| view.run_lasso_action(Some(id), window, cx)),
            )
        }))
}
