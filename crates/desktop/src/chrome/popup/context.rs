use browser_core::NEW_TAB;
use gpui::{Context, Div, div, prelude::*, px};

use crate::{lively::Palette, window::BrowserWindow};

use super::row;

pub(super) fn tab_search(
    browser: &BrowserWindow,
    palette: Palette,
    cx: &Context<BrowserWindow>,
) -> Div {
    let query = browser.popup_input.read(cx).text().to_lowercase();
    super::body("Search Tabs", palette)
        .child(
            div()
                .border_1()
                .border_color(gpui::rgb(palette.outline))
                .rounded(px(8.))
                .px(px(8.))
                .child(browser.popup_input.clone()),
        )
        .child(
            super::scroll("search-tab-results").children(browser.tabs.iter().filter_map(
                |tab| {
                    let title = tab.label();
                    if !title.to_lowercase().contains(&query)
                        && !tab.address.to_lowercase().contains(&query)
                    {
                        return None;
                    }
                    let id = tab.id;
                    Some(
                        row(
                            ("select-tab", id.value()),
                            if tab.address == NEW_TAB {
                                "home"
                            } else {
                                "globe"
                            },
                            title.to_owned(),
                            palette,
                        )
                        .on_click(
                            cx.listener(move |view, _, window, cx| view.activate_search_result(id, window, cx)),
                        ),
                    )
                },
            )),
        )
}
