mod address;
mod download_ring;
mod proxy;
mod trailing;

pub(crate) use trailing::downloads_offset;

use browser_core::NavigationCommand;
use design_tokens::Fills;
use gpui::{Context, Div, Stateful, Window, div, prelude::*, px};

use crate::{chrome, icons::icon, lively::Palette, window::BrowserWindow};

/// The toolbar's height, and the size of its buttons: the canvas's (`design_tokens::toolbar`).
pub(crate) const HEIGHT: f32 = 44.;
pub(crate) const CLOSE_BUTTON_SIZE: f32 = 24.;
pub(crate) const MENU_BUTTON_SIZE: f32 = 32.;
pub(crate) const MENU_BUTTON_GAP: f32 = 2.;
/// Between the navigation buttons, and between the parts of the row.
const NAV_GAP: f32 = 4.;
/// Round the address, which fills the row in the strip's layout.
const ADDRESS_MARGIN: f32 = 6.;

pub(crate) fn trailing_inset(horizontal: bool) -> f32 {
    if horizontal { 10. } else { 8. }
}

/// A button without a ground that takes a wash under the pointer, as the canvas draws its buttons:
/// a rounded square, its corners a little under a third of its side.
pub(crate) fn round_button(
    id: &'static str,
    size: f32,
    palette: Palette,
    enabled: bool,
) -> Stateful<Div> {
    let fills = Fills::of(palette.dark);
    let base = div()
        .id(id)
        .flex_none()
        .size(px(size))
        .flex()
        .items_center()
        .justify_center()
        .rounded(px((size * 0.3).round()));
    if enabled {
        base.cursor_pointer()
            .hover(move |style| style.bg(fills.ghost))
            .active(move |style| style.bg(fills.actions_hover))
    } else {
        base
    }
}

pub(crate) fn chrome_button(
    glyph: &'static str,
    size: f32,
    palette: Palette,
    enabled: bool,
) -> Stateful<Div> {
    round_button(glyph, size, palette, enabled).child(icon(
        glyph,
        (size * 0.53).round(),
        if enabled {
            palette.icon
        } else {
            palette.disabled
        },
    ))
}

pub(crate) fn render(
    browser: &BrowserWindow,
    page_width: f32,
    horizontal: bool,
    rail_width: f32,
    palette: Palette,
    window: &Window,
    cx: &Context<BrowserWindow>,
) -> Stateful<Div> {
    // Whoever has the window's buttons has the room for them. The sidebar does, unless it is
    // hidden, or collapsed under a toolbar that runs over it: then this row does. Only with the
    // sidebar hidden is there a button here to bring it back.
    let hidden_tabs = !horizontal && browser.profile.hide_tabs;
    let leading =
        hidden_tabs || chrome::RailMode::of(&browser.profile, horizontal).toolbar_on_top();
    let inset = if leading {
        chrome::window_inset(window)
    } else {
        0.
    };
    let padding = if horizontal { 12. } else { 4. };
    let trailing_inset = trailing_inset(horizontal);
    let nav_buttons = 2
        + u8::from(browser.profile.preferences.toolbar.forward)
        + u8::from(hidden_tabs)
        + u8::from(browser.profile.show_home_button);
    let navigation_width = inset + f32::from(nav_buttons) * (MENU_BUTTON_SIZE + NAV_GAP) - NAV_GAP
        + if leading && browser.kind.is_private() {
            chrome::PRIVATE_BADGE_WIDTH + NAV_GAP
        } else {
            0.
        };
    let chip = proxy::chip(browser, palette, window, cx);
    // The proxy's chip sits just after the address, and takes its room from it.
    let beside = chip.as_ref().map_or(0., |chip| chip.width + 8.);
    let compact_agent = page_width < navigation_width + 412. + beside;
    let trailing_width = trailing::width(browser, compact_agent, horizontal);
    let inner = page_width - padding - trailing_inset - 16.;
    let available = (inner - navigation_width - trailing_width).max(50.);
    let centered = inner - 2. * navigation_width.max(trailing_width);
    let address_width = if horizontal {
        // Under the strip the address fills what the buttons leave, as the canvas draws it.
        (page_width
            - padding
            - trailing_inset
            - navigation_width
            - trailing_width
            - beside
            - 2. * (NAV_GAP + ADDRESS_MARGIN))
            .max(50.)
    } else {
        (centered - beside)
            .clamp(320., 640.)
            .min((available - beside).max(50.))
    };
    let nav = navigation(browser, hidden_tabs, leading, inset, palette, cx);
    let trailing = trailing::render(browser, compact_agent, horizontal, palette, cx);
    if horizontal {
        return div()
            .id("page-bar")
            .w_full()
            .h(px(HEIGHT))
            .flex_none()
            .flex()
            .items_center()
            .gap(px(NAV_GAP))
            .pl(px(padding))
            .pr(px(trailing_inset))
            .child(nav)
            .child({
                let address = address::render(browser, address_width, palette, window, cx);
                let beside = match chip {
                    Some(chip) => div()
                        .flex_none()
                        .flex()
                        .items_center()
                        .gap(px(8.))
                        .child(address)
                        .child(chip.element)
                        .into_any_element(),
                    None => address.into_any_element(),
                };
                div().mx(px(ADDRESS_MARGIN)).flex_none().child(beside)
            })
            .child(div().flex_1())
            .child(trailing);
    }
    // As the window's top row, the toolbar's empty parts move the window, as a title bar does.
    let drag = || chrome::drag_handle().h(px(HEIGHT)).flex_1();
    div()
        .id("page-bar")
        .w_full()
        .h(px(HEIGHT))
        .flex_none()
        .flex()
        .items_center()
        .gap(px(8.))
        .pl(px(if rail_width > 0. { 4. } else { padding }))
        .pr(px(trailing_inset))
        .child(
            div()
                .flex()
                .items_center()
                .flex_1()
                .min_w(px(navigation_width))
                .child(nav)
                .child(drag()),
        )
        .child({
            let address = address::render(browser, address_width, palette, window, cx);
            match chip {
                Some(chip) => div()
                    .flex_none()
                    .flex()
                    .items_center()
                    .gap(px(8.))
                    .child(address)
                    .child(chip.element)
                    .into_any_element(),
                None => address.into_any_element(),
            }
        })
        .child(
            div()
                .flex()
                .items_center()
                .justify_end()
                .flex_1()
                .min_w(px(trailing_width))
                .child(drag())
                .child(trailing),
        )
}

fn navigation(
    browser: &BrowserWindow,
    hidden: bool,
    leading: bool,
    inset: f32,
    palette: Palette,
    cx: &Context<BrowserWindow>,
) -> Div {
    let nav = browser
        .tabs
        .active()
        .map(|tab| tab.navigation)
        .unwrap_or_default();
    div()
        .flex()
        .items_center()
        .gap(px(NAV_GAP))
        .when(leading, |row| {
            row.child(chrome::drag_region(inset))
                .when(hidden, |row| {
                    row.child(
                        chrome_button("rail", MENU_BUTTON_SIZE, palette, true)
                            .on_click(cx.listener(|view, _, _, cx| view.toggle_rail(cx))),
                    )
                })
                .when(browser.kind.is_private(), |row| {
                    row.child(chrome::private_badge(browser.kind, palette))
                })
        })
        .child(navigation_button(true, nav.can_go_back, palette, cx))
        .when(browser.profile.preferences.toolbar.forward, |row| {
            row.child(navigation_button(false, nav.can_go_forward, palette, cx))
        })
        .child(
            chrome_button(
                if nav.loading { "close" } else { "reload" },
                MENU_BUTTON_SIZE,
                palette,
                true,
            )
            .on_click(cx.listener(|view, _, _, _| view.reload(true))),
        )
        .when(browser.profile.show_home_button, |row| {
            row.child(
                chrome_button("home", MENU_BUTTON_SIZE, palette, true)
                    .on_click(cx.listener(|view, _, window, cx| view.open_home(window, cx))),
            )
        })
}

/// Back or Forward: a click goes one page, a long press or right click lists the pages that
/// way.
fn navigation_button(
    back: bool,
    enabled: bool,
    palette: Palette,
    cx: &Context<BrowserWindow>,
) -> Stateful<Div> {
    let glyph = if back { "back" } else { "forward" };
    chrome_button(glyph, MENU_BUTTON_SIZE, palette, enabled).when(enabled, |button| {
        button
            .on_click(cx.listener(move |view, _, _, _| {
                if !view.take_held_navigation() {
                    view.command(if back {
                        NavigationCommand::Back
                    } else {
                        NavigationCommand::Forward
                    });
                }
            }))
            .on_mouse_down(
                gpui::MouseButton::Left,
                cx.listener(move |view, event: &gpui::MouseDownEvent, window, cx| {
                    view.press_navigation(back, event.position, window, cx)
                }),
            )
            .on_mouse_up(
                gpui::MouseButton::Left,
                cx.listener(|view, _, _, _| view.release_navigation()),
            )
            .on_mouse_down(
                gpui::MouseButton::Right,
                cx.listener(move |view, event: &gpui::MouseDownEvent, window, cx| {
                    view.show_navigation_list(back, event.position, window, cx)
                }),
            )
    })
}

pub(crate) fn close_button(palette: Palette) -> Stateful<Div> {
    round_button("close-tab", CLOSE_BUTTON_SIZE, palette, true).child(icon(
        "close",
        11.,
        palette.muted,
    ))
}
