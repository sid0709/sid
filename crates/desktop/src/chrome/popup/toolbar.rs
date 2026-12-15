mod downloads;
mod extensions;
mod extras;
mod proxy;
mod shields;
mod suggestions;
pub(super) use suggestions::suggestions;
mod menu;
mod page;
#[cfg(target_os = "macos")]
mod panel;
mod profile;
mod rows;

pub(super) use downloads::downloads;
pub(crate) use extensions::can_pin;
pub(super) use extensions::extensions;
pub(super) use extras::{language_picker, media, reading_list, split_picker};
pub(super) use menu::browser_menu;
#[cfg(target_os = "macos")]
pub(crate) use panel::MenuPanels;
pub(super) use profile::profile;
pub(crate) use profile::{PROFILE_COLORS, color_mark, profile_badge, profile_mark};
pub(super) use proxy::proxy;
pub(super) use shields::shields;

use std::cell::Cell;

use gpui::{
    AnyWindowHandle, App, Context, MouseButton, MouseDownEvent, Window, div, prelude::*, px,
};

use crate::{
    chrome::{PRIVATE_BADGE_WIDTH, tabs::horizontal_height},
    icons::icon,
    lively::Palette,
    toolbar,
    window::BrowserWindow,
};

use super::Popup;

pub(crate) const CORNER_RADIUS: i32 = 22;

/// The height of the tip over a toolbar menu, which points at its button.
const TIP: f32 = 11.;

pub(crate) fn surface(palette: Palette) -> u32 {
    if palette.dark {
        0x27272b
    } else {
        palette.surface
    }
}

thread_local! {
    /// The browser window whose toolbar menu is being drawn in a panel of its own (macOS), for
    /// [`listen`] to run the menu's handlers in.
    static PANEL_HOST: Cell<Option<AnyWindowHandle>> = const { Cell::new(None) };
}

/// Draws a toolbar menu for a panel of its own: its handlers run in `host`, the browser window the
/// panel belongs to.
#[cfg(target_os = "macos")]
fn for_panel<R>(host: AnyWindowHandle, draw: impl FnOnce() -> R) -> R {
    let outer = PANEL_HOST.replace(Some(host));
    let drawn = draw();
    PANEL_HOST.set(outer);
    drawn
}

/// A handler for a toolbar menu, which every row of these menus is given: what `cx.listener`
/// makes, except that when the menu is drawn in a panel of its own the handler still runs in the
/// browser window, with that window's `Window`, though the press came to the panel. A tab opened
/// or a field focused from the menu then belongs to the browser window.
fn listen<E: 'static>(
    cx: &Context<BrowserWindow>,
    handler: impl Fn(&mut BrowserWindow, &E, &mut Window, &mut Context<BrowserWindow>) + 'static,
) -> impl Fn(&E, &mut Window, &mut App) + 'static {
    let view = cx.weak_entity();
    let host = PANEL_HOST.get();
    move |event, window, cx| match host {
        None => {
            let _ = view.update(cx, |view, cx| handler(view, event, window, cx));
        }
        Some(host) => {
            let _ = host.update(cx, |_, window, cx| {
                view.update(cx, |view, cx| handler(view, event, window, cx))
            });
        }
    }
}

/// Where a toolbar menu goes in the window: under its button, or the proxy's card under its chip.
#[derive(Clone, Copy, PartialEq, Debug)]
pub(crate) struct Placement {
    /// The menu's left edge, its top under its tip, and its width, in the window's points.
    left: f32,
    top: f32,
    width: f32,
    /// Where the tip that points at the button starts, from the menu's left edge.
    tip: f32,
    /// The row of buttons the menus hang from, left, right, top and bottom: a press there is the
    /// buttons' own and not one outside the menu.
    buttons: (f32, f32, f32, f32),
}

pub(crate) fn placement(
    browser: &BrowserWindow,
    popup: Popup,
    page_right: f32,
    horizontal: bool,
) -> Placement {
    // The proxy's card opens under its chip beside the address, the others under their
    // buttons at the row's end.
    let chip = (popup == Popup::Proxy)
        .then(|| browser.proxy_chip.get())
        .flatten();
    let button_size = toolbar::MENU_BUTTON_SIZE;
    let stride = button_size + toolbar::MENU_BUTTON_GAP;
    let buttons_right = page_right - toolbar::trailing_inset(horizontal);
    let profile_slot = if !browser.kind.is_private() {
        stride
    } else if horizontal {
        PRIVATE_BADGE_WIDTH + toolbar::MENU_BUTTON_GAP
    } else {
        0.
    };
    let buttons_left = buttons_right - stride * 2. - profile_slot - button_size;
    let offset = match popup {
        Popup::Extensions => 2. * stride + profile_slot,
        Popup::Shields => stride + profile_slot,
        Popup::Profile => stride,
        // Under its own button, wherever the person's choice of buttons put it.
        Popup::Downloads => toolbar::downloads_offset(browser, horizontal).unwrap_or(0.),
        _ => 0.,
    };
    let center_y = toolbar::HEIGHT / 2. + if horizontal { horizontal_height() } else { 0. };
    let buttons_bottom = center_y + button_size / 2.;
    let center_x = chip.map_or(buttons_right - button_size / 2. - offset, |chip| {
        chip.center().x.to_f64() as f32
    });
    let widest = match popup {
        Popup::Profile | Popup::Extensions => 340.,
        Popup::Downloads => 380.,
        Popup::Proxy => 320.,
        _ => 300.,
    };
    let width = (page_right - 16.).clamp(1., widest);
    let lead = match popup {
        Popup::Profile => width - 56.,
        Popup::Proxy => width / 2.,
        _ => width - 30.,
    };
    let left = (center_x - lead).clamp(8., (page_right - width - 8.).max(8.));
    let tip = (center_x - left - 12.).clamp(0., (width - 24.).max(0.));
    let top = chip.map_or(buttons_bottom, |chip| chip.bottom().to_f64() as f32) + 8.;
    Placement {
        left,
        top,
        width,
        tip,
        buttons: (
            buttons_left,
            buttons_right,
            buttons_bottom - button_size,
            buttons_bottom,
        ),
    }
}

/// Closes the menu when the window is pressed anywhere but on the menus' buttons and the proxy's
/// chip, which open and close it themselves.
fn close_when_pressed_outside(
    popup: Popup,
    placement: Placement,
    cx: &Context<BrowserWindow>,
) -> impl Fn(&MouseDownEvent, &mut Window, &mut App) + 'static {
    let (left, right, top, bottom) = placement.buttons;
    cx.listener(move |view, event: &MouseDownEvent, window, cx| {
        let on_menu_buttons = event.position.x >= px(left)
            && event.position.x <= px(right)
            && event.position.y >= px(top)
            && event.position.y <= px(bottom);
        let on_chip = view
            .proxy_chip
            .get()
            .is_some_and(|chip| chip.contains(&event.position));
        if event.button == MouseButton::Left
            && !on_menu_buttons
            && !on_chip
            && view.popup == Some(popup)
        {
            view.close_popup(window, cx);
        }
    })
}

/// A toolbar menu drawn in the window, which cuts it off at its bottom edge: where no panel is
/// made for it.
pub(crate) fn overlay(
    browser: &BrowserWindow,
    popup: Popup,
    page_right: f32,
    height: f32,
    horizontal: bool,
    palette: Palette,
    cx: &Context<BrowserWindow>,
) -> impl IntoElement {
    let placement = placement(browser, popup, page_right, horizontal);
    let menu_height = (height - placement.top - 8.).max(20.);
    div()
        .id("toolbar-popup-overlay")
        .absolute()
        .top(px(placement.top - TIP))
        .left(px(placement.left))
        .w(px(placement.width))
        .pt(px(TIP))
        .on_mouse_down_out(close_when_pressed_outside(popup, placement, cx))
        .child(
            div()
                .id("toolbar-popup-scroll")
                .relative()
                .max_h(px(menu_height))
                .overflow_y_scroll()
                .child(browser.viewport.capture_overlay(CORNER_RADIUS))
                .child(super::panel(browser, popup, palette, None, cx)),
        )
        .child(tip(popup, placement.tip, palette))
}

/// What stays in the window of a toolbar menu drawn in a panel of its own: it closes the menu
/// when the window is pressed outside it. It takes a point where the panel lies over the window,
/// so every press the window gets is outside the menu.
pub(crate) fn press_outside(
    browser: &BrowserWindow,
    popup: Popup,
    page_right: f32,
    horizontal: bool,
    cx: &Context<BrowserWindow>,
) -> impl IntoElement {
    let placement = placement(browser, popup, page_right, horizontal);
    div()
        .id("toolbar-popup-outside")
        .absolute()
        .top(px(placement.top))
        .left(px(placement.left))
        .size(px(1.))
        .on_mouse_down_out(close_when_pressed_outside(popup, placement, cx))
}

/// The tip over a toolbar menu that points at its button, `left` from the menu's left edge.
fn tip(popup: Popup, left: f32, palette: Palette) -> impl IntoElement {
    div()
        .absolute()
        .top_0()
        .left(px(left))
        .size(px(24.))
        .child(
            icon(
                "popover-tip",
                24.,
                if matches!(popup, Popup::Shields | Popup::Proxy) {
                    crate::controls::Tones::of(palette).raised
                } else {
                    surface(palette)
                },
            )
            .absolute(),
        )
        .child(icon("popover-tip-outline", 24., palette.outline).absolute())
}
