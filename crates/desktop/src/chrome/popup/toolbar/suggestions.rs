use gpui::{Context, Div, div, prelude::*, px, rgb};

use crate::{
    lively::Palette,
    window::{BrowserWindow, suggestions::Suggestion},
};

use super::rows::{actionable, menu_row};

pub(in crate::chrome::popup) fn suggestions(
    browser: &BrowserWindow,
    palette: Palette,
    cx: &Context<BrowserWindow>,
) -> Div {
    let (values, selected) = browser.suggestion_items();
    div()
        .p(px(6.))
        .children(values.iter().enumerate().map(|(index, value)| {
            actionable(
                menu_row(
                    ("suggestion", index),
                    match value {
                        Suggestion::Bookmark(_) => "bookmark",
                        Suggestion::History(_) => "history",
                        Suggestion::Search(_) => "search",
                    },
                    value.label().to_owned(),
                    palette,
                ),
                palette,
            )
            .when(selected == Some(index), |row| row.bg(rgb(palette.wash)))
            .on_click(
                cx.listener(move |view, _, window, cx| view.open_suggestion(index, window, cx)),
            )
        }))
}
