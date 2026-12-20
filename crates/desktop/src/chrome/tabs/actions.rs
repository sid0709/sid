//! The button of the tab actions, which is the first thing after the window's buttons in the strip
//! across the top and in the sidebar of vertical tabs.

use design_tokens::{Fills, strip};
use gpui::{Context, Div, Stateful, div, prelude::*};

use crate::{
    chrome::popup::Popup, hint::hint, icons::icon, lively::Palette, locale::t,
    window::BrowserWindow,
};

/// The button that opens the search of tabs, as the canvas's "Tab actions".
pub(super) fn tab_actions(
    browser: &BrowserWindow,
    palette: Palette,
    cx: &Context<BrowserWindow>,
) -> Stateful<Div> {
    let fills = Fills::of(palette.dark);
    let open = browser.popup == Some(Popup::TabSearch);
    div()
        .id("tab-actions")
        .flex_none()
        .size(strip::ACTIONS_BUTTON)
        .flex()
        .items_center()
        .justify_center()
        .rounded(strip::ACTIONS_RADIUS)
        .cursor_pointer()
        .bg(if open {
            fills.actions_open
        } else {
            fills.actions
        })
        .hover(move |style| style.bg(fills.actions_hover))
        .child(icon("tab-actions", 16., palette.ink))
        .child(browser.popup_openers.mark(Popup::TabSearch))
        .when(!open && browser.popup.is_none(), |button| {
            button.tooltip(hint(
                t("Search tabs"),
                browser.viewport.overlay_cell(),
                palette.dark,
            ))
        })
        .on_click(cx.listener(|view, _, window, cx| view.toggle_tab_search(window, cx)))
}
