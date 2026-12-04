mod extensions;
mod extras;
mod shields;
mod suggestions;
pub(super) use suggestions::suggestions;
mod menu;
mod page;
mod profile;
mod rows;

pub(super) use extensions::extensions;
pub(super) use extras::{language_picker, reading_list, split_picker};
pub(super) use menu::browser_menu;
pub(super) use profile::profile;
pub(crate) use profile::{PROFILE_COLORS, profile_mark};
pub(super) use shields::shields;
pub(crate) use shields::shields_glyph;

use gpui::{Context, MouseButton, MouseDownEvent, div, prelude::*, px};

use crate::{
    chrome::tabs::HORIZONTAL_HEIGHT, icons::icon, lively::Palette, toolbar, window::BrowserWindow,
};

use super::Popup;

pub(crate) const CORNER_RADIUS: i32 = 22;

pub(crate) fn surface(palette: Palette) -> u32 {
    if palette.dark {
        0x27272b
    } else {
        palette.surface
    }
}

pub(crate) fn overlay(
    browser: &BrowserWindow,
    popup: Popup,
    page_right: f32,
    height: f32,
    horizontal: bool,
    palette: Palette,
    cx: &Context<BrowserWindow>,
) -> impl IntoElement {
    let profile = popup == Popup::Profile;
    let button_size = toolbar::MENU_BUTTON_SIZE;
    let stride = button_size + toolbar::MENU_BUTTON_GAP;
    let buttons_right = page_right - toolbar::trailing_inset(horizontal);
    let buttons_left = buttons_right - stride * 3. - button_size;
    let slot = match popup {
        Popup::Extensions => 3.,
        Popup::Shields => 2.,
        Popup::Profile => 1.,
        _ => 0.,
    };
    let center_x = buttons_right - button_size / 2. - slot * stride;
    let center_y = toolbar::HEIGHT / 2. + if horizontal { HORIZONTAL_HEIGHT } else { 0. };
    let buttons_bottom = center_y + button_size / 2.;
    let width = (page_right - 16.).clamp(1., if profile { 340. } else { 300. });
    let left = (center_x - width + if profile { 56. } else { 30. })
        .clamp(8., (page_right - width - 8.).max(8.));
    let tip = (center_x - left - 12.).clamp(0., (width - 24.).max(0.));
    let top = buttons_bottom + 8.;
    let menu_height = (height - top - 8.).max(20.);

    div()
        .id("toolbar-popup-overlay")
        .absolute()
        .top(px(top - 11.))
        .left(px(left))
        .w(px(width))
        .pt(px(11.))
        .on_mouse_down_out(
            cx.listener(move |view, event: &MouseDownEvent, window, cx| {
                let on_menu_buttons = event.position.x >= px(buttons_left)
                    && event.position.x <= px(buttons_right)
                    && event.position.y >= px(buttons_bottom - button_size)
                    && event.position.y <= px(buttons_bottom);
                if event.button == MouseButton::Left
                    && !on_menu_buttons
                    && view.popup == Some(popup)
                {
                    view.close_popup(window, cx);
                }
            }),
        )
        .child(
            div()
                .id("toolbar-popup-scroll")
                .relative()
                .max_h(px(menu_height))
                .overflow_y_scroll()
                .child(browser.viewport.capture_overlay(CORNER_RADIUS))
                .child(super::panel(browser, popup, palette, None, cx)),
        )
        .child(
            div()
                .absolute()
                .top_0()
                .left(px(tip))
                .size(px(24.))
                .child(icon("popover-tip", 24., surface(palette)).absolute())
                .child(icon("popover-tip-outline", 24., palette.outline).absolute()),
        )
}
