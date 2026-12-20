//! The first row of the expanded sidebar, as the canvas draws it: the window's buttons with the
//! button of the tab actions after them. The button that narrows the sidebar is at the row's end.
//! The navigation and the address are in the toolbar beside the sidebar, as they are over a
//! collapsed one, and under the row the favorites begin.

use design_tokens::{rail, strip};

use super::*;

/// How far down the row with the window's buttons ends, as the canvas has it: 8 px of the
/// sidebar's padding, then a row of 36. The window's buttons stand in the middle of the strip's row
/// (`tabs::lights_row`), a little above where the middle of this one is, which is 26.
pub(crate) fn title_height() -> f32 {
    TITLE_TOP + TITLE_ROW
}

/// The padding over the row, and the row.
const TITLE_TOP: f32 = 8.;
const TITLE_ROW: f32 = 36.;

/// How far down the favorites begin: under the row, and the room between the parts.
pub(super) fn body_start() -> f32 {
    title_height() + f32::from(rail::GAP)
}

pub(super) fn row(
    browser: &BrowserWindow,
    window: &Window,
    palette: Palette,
    cx: &Context<BrowserWindow>,
) -> Div {
    // The window's buttons are over the sidebar's own padding.
    let buttons = (window_inset(window) - f32::from(rail::PAD_LEFT)).max(0.);
    div()
        .h(px(title_height()))
        .pt(px(TITLE_TOP))
        .flex_none()
        .flex()
        .items_center()
        .gap(px(4.))
        .child(drag_region(buttons))
        .when(browser.kind.is_private(), |row| {
            row.child(crate::chrome::private_badge(browser.kind, palette))
        })
        .child(super::super::actions::tab_actions(browser, palette, cx).keeps_press())
        // The row's empty part moves the window, as a title bar does.
        .child(drag_handle().h_full().flex_1())
        .child(collapse_button(palette, cx))
}

/// The button that narrows the sidebar to its icons: Tab search's size, at the row's end, where
/// the sidebar's edge is. The collapsed sidebar opens from the same place it comes from.
fn collapse_button(palette: Palette, cx: &Context<BrowserWindow>) -> Stateful<Div> {
    chrome_button(
        "tab-collapse",
        f32::from(strip::ACTIONS_BUTTON),
        palette,
        true,
    )
    .tooltip(tip(t("Collapse Tabs"), palette))
    .keeps_press()
    .on_click(cx.listener(|view, _, _, cx| view.toggle_rail_collapsed(cx)))
}
