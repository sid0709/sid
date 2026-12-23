mod avatar;
mod downloads;
mod extensions;
mod extras;
mod proxy;
mod shields;
mod menu;
mod page;
#[cfg(any(target_os = "macos", target_os = "windows"))]
#[cfg_attr(target_os = "windows", path = "toolbar/panel/windows.rs")]
mod panel;
mod profile;
mod rows;

pub(crate) use avatar::{initials, profile_avatar};
pub(super) use downloads::downloads;
pub(crate) use extensions::can_pin;
pub(super) use extensions::extensions;
pub(super) use extras::{media, reading_list};
pub(super) use menu::browser_menu;
#[cfg(any(target_os = "macos", target_os = "windows"))]
pub(crate) use panel::MenuPanels;
pub(super) use profile::profile;
pub(crate) use profile::{PROFILE_COLORS, picture_image, profile_badge, profile_mark};
pub(super) use proxy::proxy;
pub(super) use shields::shields;

use std::cell::Cell;

use gpui::{
    AnyWindowHandle, App, Context, Corner, MouseButton, MouseDownEvent, Window, anchored, div,
    point, prelude::*, px,
};

use design_tokens::popup as measure;

use crate::{
    chrome::{BarLayout, PRIVATE_BADGE_WIDTH},
    lively::Palette,
    toolbar,
    window::BrowserWindow,
};

use super::Popup;

thread_local! {
    /// The browser window whose toolbar menu is being drawn in a panel of its own (macOS), for
    /// [`listen`] to run the menu's handlers in.
    static PANEL_HOST: Cell<Option<AnyWindowHandle>> = const { Cell::new(None) };
}

/// Draws a toolbar menu for a panel of its own: its handlers run in `host`, the browser window the
/// panel belongs to.
#[cfg(any(target_os = "macos", target_os = "windows"))]
fn for_panel<R>(host: AnyWindowHandle, draw: impl FnOnce() -> R) -> R {
    let outer = PANEL_HOST.replace(Some(host));
    let drawn = draw();
    PANEL_HOST.set(outer);
    drawn
}

/// Whether what is being drawn now goes into a menu's own panel and not into the browser window.
#[cfg(target_os = "windows")]
pub(super) fn drawing_in_panel() -> bool {
    PANEL_HOST.get().is_some()
}

/// Stands in for the context in `native/fallback.rs`, so that its `cx.listener` is [`listen`]: on
/// Windows the menus drawn there stand in panels of their own too.
#[cfg(target_os = "windows")]
pub(in crate::chrome::popup) struct InBrowserWindow<'a, 'b>(
    pub(in crate::chrome::popup) &'a Context<'b, BrowserWindow>,
);

#[cfg(target_os = "windows")]
impl InBrowserWindow<'_, '_> {
    pub(in crate::chrome::popup) fn listener<E: 'static>(
        &self,
        handler: impl Fn(&mut BrowserWindow, &E, &mut Window, &mut Context<BrowserWindow>) + 'static,
    ) -> impl Fn(&E, &mut Window, &mut App) + 'static {
        listen(self.0, handler)
    }
}

#[cfg(target_os = "windows")]
impl<'b> std::ops::Deref for InBrowserWindow<'_, 'b> {
    type Target = Context<'b, BrowserWindow>;

    fn deref(&self) -> &Self::Target {
        self.0
    }
}

/// A handler for a menu that may stand in a panel, which every row of these menus is given: what
/// `cx.listener` makes, except that when the menu is drawn in a panel of its own the handler still
/// runs in the browser window, with that window's `Window`, though the press came to the panel. A
/// tab opened or a field focused from the menu then belongs to the browser window.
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
    /// The menu's left edge, its top and its width, in the window's points.
    left: f32,
    top: f32,
    width: f32,
    /// The row of buttons the menus hang from, left, right, top and bottom: a press there is the
    /// buttons' own and not one outside the menu.
    buttons: (f32, f32, f32, f32),
}

#[cfg(target_os = "windows")]
impl Placement {
    /// A menu opened at the pointer, its top left corner at `left`, `top`: it hangs from no
    /// button.
    pub(crate) fn at(left: f32, top: f32, width: f32) -> Self {
        Self {
            left,
            top,
            width,
            buttons: (0., 0., 0., 0.),
        }
    }
}

/// How far the middle of the button a menu hangs from is from the menu button's, for the buttons
/// at the row's end (the extensions', the shields' and the profile's): `stride` is a button and its
/// gap, `profile_slot` what the profile's button takes (or the badge of a private window), and
/// `line` the line before the profile's button.
fn end_offset(popup: Popup, stride: f32, profile_slot: f32, line: f32) -> Option<f32> {
    match popup {
        Popup::Extensions => Some(2. * stride + profile_slot + line),
        Popup::Shields => Some(stride + profile_slot + line),
        Popup::Profile => Some(stride),
        _ => None,
    }
}

pub(crate) fn placement(
    browser: &BrowserWindow,
    popup: Popup,
    page_right: f32,
    layout: BarLayout,
) -> Placement {
    // The proxy's card opens under its chip beside the address, the others under their
    // buttons at the row's end.
    let chip = (popup == Popup::Proxy)
        .then(|| browser.proxy_chip.get())
        .flatten();
    let button_size = toolbar::MENU_BUTTON_SIZE;
    let stride = button_size + toolbar::MENU_BUTTON_GAP;
    let buttons_right = page_right - layout.inset();
    let profile_slot = if !browser.kind.is_private() {
        stride
    } else if layout.badge_after() {
        PRIVATE_BADGE_WIDTH + toolbar::MENU_BUTTON_GAP
    } else {
        0.
    };
    // The line that stands before the profile's button puts the buttons before it that much
    // farther from the menu's.
    let line = toolbar::profile_line(browser, layout);
    let buttons_left = buttons_right - stride * 2. - profile_slot - button_size - line;
    let offset = end_offset(popup, stride, profile_slot, line).unwrap_or_else(|| match popup {
        // Under its own button, wherever the person's choice of buttons put it.
        Popup::Downloads => toolbar::downloads_offset(browser, layout).unwrap_or(0.),
        _ => 0.,
    });
    let center_y = layout.center();
    // Windows: a maximized window's top row begins under the screen's edge.
    #[cfg(target_os = "windows")]
    let center_y = browser.top_edge + center_y;
    let buttons_bottom = center_y + button_size / 2.;
    let center_x = chip.map_or(buttons_right - button_size / 2. - offset, |chip| {
        chip.center().x.to_f64() as f32
    });
    let widest = match popup {
        Popup::More => measure::BROWSER_WIDTH,
        Popup::Profile => measure::PROFILE_WIDTH,
        Popup::Extensions | Popup::Downloads => measure::PANEL_WIDTH,
        Popup::Proxy | Popup::Shields => measure::DIALOG_WIDTH,
        _ => 300.,
    };
    let width = (page_right - 16.).clamp(1., widest);
    // As the canvas puts a menu: its right edge is its button's. The proxy's card hangs from the
    // middle of its chip.
    let wanted = match chip {
        Some(_) => center_x - width / 2.,
        None => center_x + button_size / 2. - width,
    };
    let left = wanted.clamp(8., (page_right - width - 8.).max(8.));
    let top = chip.map_or(buttons_bottom, |chip| chip.bottom().to_f64() as f32) + measure::GAP;
    Placement {
        left,
        top,
        width,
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

/// A toolbar menu drawn in the window, where no panel is made for it. The window's bottom edge
/// would cut it off, so it stands higher up where it must, as the panel's menu does on a screen
/// (the window moves it in as far as it must to show all of it), and scrolls only where it is
/// taller than the window.
pub(crate) fn overlay(
    browser: &BrowserWindow,
    popup: Popup,
    page_right: f32,
    height: f32,
    layout: BarLayout,
    palette: Palette,
    cx: &Context<BrowserWindow>,
) -> impl IntoElement {
    let placement = placement(browser, popup, page_right, layout);
    let menu_height = (height - 16.).max(20.);
    anchored()
        .position(point(px(placement.left), px(placement.top)))
        .anchor(Corner::TopLeft)
        .snap_to_window_with_margin(px(8.))
        .child(
            div()
                .id("toolbar-popup-overlay")
                .w(px(placement.width))
                .on_mouse_down_out(close_when_pressed_outside(popup, placement, cx))
                .child(super::look::lifted_over_page(
                    popup,
                    palette,
                    Some(menu_height),
                    [
                        browser
                            .viewport
                            .capture_overlay(super::corner(popup) as i32)
                            .into_any_element(),
                        super::panel(browser, popup, palette, None, cx).into_any_element(),
                    ],
                )),
        )
}

/// What stays in the window of a toolbar menu drawn in a panel of its own: it closes the menu
/// when the window is pressed outside it. It takes a point where the panel lies over the window,
/// so every press the window gets is outside the menu.
pub(crate) fn press_outside(
    browser: &BrowserWindow,
    popup: Popup,
    page_right: f32,
    layout: BarLayout,
    cx: &Context<BrowserWindow>,
) -> impl IntoElement {
    let placement = placement(browser, popup, page_right, layout);
    div()
        .id("toolbar-popup-outside")
        .absolute()
        .top(px(placement.top))
        .left(px(placement.left))
        .size(px(1.))
        .on_mouse_down_out(close_when_pressed_outside(popup, placement, cx))
}

/// What stays in the window of a menu opened at the pointer and drawn in a panel of its own: a
/// press of any button in the window puts it away, as one does a menu of the system.
#[cfg(target_os = "windows")]
pub(crate) fn press_outside_pointer_menu(
    popup: Popup,
    placement: Placement,
    cx: &Context<BrowserWindow>,
) -> impl IntoElement {
    div()
        .id("pointer-popup-outside")
        .absolute()
        .top(px(placement.top))
        .left(px(placement.left))
        .size(px(1.))
        .on_mouse_down_out(cx.listener(move |view, _, window, cx| {
            if view.popup == Some(popup) {
                view.close_popup(window, cx);
            }
        }))
}

#[cfg(test)]
mod tests {
    use super::{Popup, end_offset};

    #[test]
    fn the_line_before_the_profile_moves_the_buttons_before_it_and_not_the_profile() {
        let (stride, slot, line) = (34., 34., 11.);
        // The menu button, the profile's, the shields' and the extensions' in a row.
        assert_eq!(end_offset(Popup::Profile, stride, slot, line), Some(34.));
        assert_eq!(
            end_offset(Popup::Shields, stride, slot, line),
            Some(34. + 34. + 11.)
        );
        assert_eq!(
            end_offset(Popup::Extensions, stride, slot, line),
            Some(2. * 34. + 34. + 11.)
        );
        // Without the profile's button, or with no line before it, nothing is added.
        assert_eq!(end_offset(Popup::Shields, stride, 0., 0.), Some(34.));
        // The other menus find their own button.
        assert_eq!(end_offset(Popup::Downloads, stride, slot, line), None);
    }
}
