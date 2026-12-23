mod address;
mod download_ring;
mod proxy;
mod trailing;

pub(crate) use address::Look;
pub(crate) use trailing::{downloads_offset, profile_line};

use browser_core::NavigationCommand;
use design_tokens::Fills;
use gpui::{
    Context, Div, InteractiveElement, MouseButton, MouseDownEvent, Stateful,
    StatefulInteractiveElement, Window, div, prelude::*, px,
};

use crate::{
    chrome::{self, BarLayout, flip::Key},
    icons::icon,
    lively::Palette,
    window::BrowserWindow,
};

/// The toolbar's height, and the size of its buttons: the canvas's (`design_tokens::toolbar`).
pub(crate) const HEIGHT: f32 = 48.;
pub(crate) const MENU_BUTTON_SIZE: f32 = 32.;
pub(crate) const MENU_BUTTON_GAP: f32 = 2.;
/// Between the navigation buttons, and between the parts of the row.
const NAV_GAP: f32 = 4.;
/// Round the address, which fills the row.
const ADDRESS_MARGIN: f32 = 6.;

/// A button without a ground that takes a wash under the pointer, as the canvas draws its buttons:
/// a rounded square, its corners a little under a third of its side.
pub(crate) fn round_button(
    id: &'static str,
    size: f32,
    palette: Palette,
    enabled: bool,
) -> Stateful<Div> {
    round_button_with(id, size, (size * 0.3).round(), palette, enabled)
}

/// A button like `round_button` with the corners the canvas gives it: 8 for the ones that go back,
/// on and again, 10 for the ones at the row's end, 7 for those inside the address.
pub(crate) fn round_button_with(
    id: &'static str,
    size: f32,
    radius: f32,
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
        .rounded(px(radius));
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

/// A button of the row's start (back, on, again, home) as the canvas draws it: 32 px with 8 px
/// corners, and its glyph `glyph_size` across (18 for the arrows, 17 for the rest).
pub(crate) fn nav_button(
    glyph: &'static str,
    glyph_size: f32,
    palette: Palette,
    enabled: bool,
) -> Stateful<Div> {
    round_button_with(
        glyph,
        MENU_BUTTON_SIZE,
        design_tokens::toolbar::NAV_RADIUS.into(),
        palette,
        enabled,
    )
    .child(icon(
        glyph,
        glyph_size,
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
    layout: BarLayout,
    rail_width: f32,
    palette: Palette,
    window: &Window,
    cx: &Context<BrowserWindow>,
) -> Stateful<Div> {
    // Whoever has the window's buttons has the room for them: the strip across the top does, and
    // so does the expanded sidebar. Only where neither is there does this row carry them.
    let hidden_tabs = layout == BarLayout::Row && browser.profile.hide_tabs;
    let leading = layout.has_window_buttons();
    let inset = if leading {
        chrome::window_inset(window)
    } else {
        0.
    };
    let strip = layout == BarLayout::Strip;
    let padding = if strip { 12. } else { 4. };
    let fills = layout.address_fills();
    let trailing_inset = layout.inset();
    // Windows: the system's buttons stand at the end of the window's top row, which this row is
    // unless the strip of tabs is above it.
    #[cfg(target_os = "windows")]
    let trailing_inset = trailing_inset + if strip { 0. } else { browser.caption_clear };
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
    let trailing_width = trailing::width(browser, layout);
    let inner = page_width - padding - trailing_inset - 16.;
    let nav = navigation(browser, hidden_tabs, leading, inset, palette, cx);
    let trailing = trailing::render(browser, layout, palette, cx);
    if fills {
        // Under the strip the address fills what the buttons leave, as the canvas draws it, and so
        // it does beside the expanded sidebar: the same gap from the navigation and from the
        // buttons at the end, whatever the window's width. The row is laid out by flex; the width
        // is what the address needs for knowing what fits in it.
        let address_width = (page_width
            - padding
            - trailing_inset
            - navigation_width
            - trailing_width
            - beside
            - 2. * (NAV_GAP + ADDRESS_MARGIN))
            .max(50.);
        let look = if strip { Look::Strip } else { Look::Side };
        let address = address::render(browser, address_width, look, palette, window, cx);
        let address = match chip {
            Some(chip) => div()
                .w_full()
                .flex()
                .items_center()
                .gap(px(8.))
                .child(browser.flip.part(Key::Address, address.flex_1().min_w_0()))
                .child(chip.element)
                .into_any_element(),
            None => browser.flip.part(Key::Address, address.w_full()),
        };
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
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .mx(px(ADDRESS_MARGIN))
                    .flex()
                    .items_center()
                    .child(address),
            )
            .child(trailing);
    }
    // As the window's top row, the toolbar's empty parts move the window, as a title bar does, and
    // the address is in the middle with room to either side for that.
    let available = (inner - navigation_width - trailing_width).max(50.);
    let centered = inner - 2. * navigation_width.max(trailing_width);
    let address_width = (centered - beside)
        .clamp(320., 640.)
        .min((available - beside).max(50.));
    let drag = || chrome::drag_handle().h(px(HEIGHT)).flex_1();
    div()
        .id("page-bar")
        .w_full()
        .h(px(HEIGHT))
        .flex_none()
        .flex()
        .items_center()
        .gap(px(8.))
        .pl(px(if rail_width > 0. { 4. } else { 12. }))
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
            let address = address::render(browser, address_width, Look::Row, palette, window, cx);
            let address = browser.flip.part(Key::Address, address);
            match chip {
                Some(chip) => div()
                    .flex_none()
                    .flex()
                    .items_center()
                    .gap(px(8.))
                    .child(address)
                    .child(chip.element)
                    .into_any_element(),
                None => address,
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
                        nav_button("rail", 17., palette, true)
                            .on_click(cx.listener(|view, _, _, cx| view.toggle_rail(cx))),
                    )
                })
                .when(browser.kind.is_private(), |row| {
                    row.child(chrome::private_badge(browser.kind, palette))
                })
        })
        .child(browser.flip.part(
            Key::Back,
            navigation_button(true, nav.can_go_back, palette, cx),
        ))
        .when(browser.profile.preferences.toolbar.forward, |row| {
            row.child(browser.flip.part(
                Key::Forward,
                navigation_button(false, nav.can_go_forward, palette, cx),
            ))
        })
        .child(
            browser
                .flip
                .part(Key::Reload, reload_button(nav.loading, palette, cx)),
        )
        .when(browser.profile.show_home_button, |row| {
            row.child(
                nav_button("home", 17., palette, true)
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
    let glyph = if back { "arrow-back" } else { "arrow-forward" };
    go_on(nav_button(glyph, 18., palette, enabled), back, enabled, cx)
}

/// What a press on Back or Forward does.
fn go_on(
    button: Stateful<Div>,
    back: bool,
    enabled: bool,
    cx: &Context<BrowserWindow>,
) -> Stateful<Div> {
    button.when(enabled, |button| {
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
                MouseButton::Left,
                cx.listener(move |view, event: &MouseDownEvent, window, cx| {
                    view.press_navigation(back, event.position, window, cx)
                }),
            )
            .on_mouse_up(
                MouseButton::Left,
                cx.listener(|view, _, _, _| view.release_navigation()),
            )
            .on_mouse_down(
                MouseButton::Right,
                cx.listener(move |view, event: &MouseDownEvent, window, cx| {
                    view.show_navigation_list(back, event.position, window, cx)
                }),
            )
    })
}

/// Reload, which is Stop while the page loads.
fn reload_button(loading: bool, palette: Palette, cx: &Context<BrowserWindow>) -> Stateful<Div> {
    reload_on(
        nav_button(if loading { "close" } else { "reload" }, 17., palette, true),
        cx,
    )
}

fn reload_on(button: Stateful<Div>, cx: &Context<BrowserWindow>) -> Stateful<Div> {
    button.on_click(cx.listener(|view, _, _, _| view.reload(true)))
}
