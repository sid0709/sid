//! The first rows of the expanded sidebar, as the canvas draws them: the window's buttons with the
//! button of the tab actions after them and back, forward and reload at the row's end, and the
//! address under it.

use design_tokens::{Fills, rail, toolbar as bar};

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

/// How far down the address ends, for what hangs from it.
pub(crate) fn address_end() -> f32 {
    title_height() + f32::from(rail::GAP) + f32::from(bar::ADDRESS_HEIGHT)
}

pub(super) fn row(
    browser: &BrowserWindow,
    window: &Window,
    palette: Palette,
    cx: &Context<BrowserWindow>,
) -> Div {
    let nav = browser
        .tabs
        .active()
        .map(|tab| tab.navigation)
        .unwrap_or_default();
    let chosen = browser.profile.preferences.toolbar;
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
        .child(super::super::actions::tab_actions(browser, palette, cx))
        // The row's empty part moves the window, as a title bar does.
        .child(drag_handle().h_full().flex_1())
        .child(toolbar::go_on(
            nav_button("rail-back", "back", 18., nav.can_go_back, palette),
            true,
            nav.can_go_back,
            cx,
        ))
        .when(chosen.forward, |row| {
            row.child(toolbar::go_on(
                nav_button("rail-forward", "forward", 18., nav.can_go_forward, palette),
                false,
                nav.can_go_forward,
                cx,
            ))
        })
        .child(toolbar::reload_on(
            nav_button(
                "rail-reload",
                if nav.loading { "close" } else { "reload" },
                if nav.loading { 16. } else { 17. },
                true,
                palette,
            ),
            cx,
        ))
        .when(browser.profile.show_home_button, |row| {
            row.child(
                nav_button("rail-home", "home", 17., true, palette)
                    .on_click(cx.listener(|view, _, window, cx| view.open_home(window, cx))),
            )
        })
}

/// Back, forward or reload: a little narrower than it is tall.
fn nav_button(
    id: &'static str,
    glyph: &'static str,
    size: f32,
    enabled: bool,
    palette: Palette,
) -> Stateful<Div> {
    let fills = Fills::of(palette.dark);
    let button = div()
        .id(id)
        .flex_none()
        .w(rail::NAV_WIDTH)
        .h(rail::NAV_HEIGHT)
        .flex()
        .items_center()
        .justify_center()
        .rounded(rail::NAV_RADIUS)
        .child(icon(
            glyph,
            size,
            if enabled {
                palette.icon
            } else {
                palette.disabled
            },
        ));
    if enabled {
        button
            .cursor_pointer()
            .hover(move |style| style.bg(fills.ghost))
            .active(move |style| style.bg(fills.actions_hover))
    } else {
        button
    }
}

/// The address, as wide as the sidebar has room for.
pub(super) fn address(
    browser: &BrowserWindow,
    window: &Window,
    palette: Palette,
    cx: &Context<BrowserWindow>,
) -> Stateful<Div> {
    let room = f32::from(rail::WIDTH - rail::PAD_LEFT - rail::PAD_RIGHT);
    toolbar::rail_address(browser, room, palette, window, cx)
}
