mod extensions;
mod extras;
mod proxy;
mod shields;
mod suggestions;
pub(super) use suggestions::suggestions;
mod menu;
mod page;
mod profile;
mod rows;

pub(super) use extensions::extensions;
pub(super) use extras::{language_picker, media, reading_list, split_picker};
pub(super) use menu::browser_menu;
pub(super) use profile::profile;
pub(crate) use profile::{PROFILE_COLORS, color_mark, profile_mark};
pub(super) use proxy::proxy;
pub(super) use shields::shields;

use gpui::{Context, MouseButton, MouseDownEvent, div, prelude::*, px};

use crate::{
    chrome::{PRIVATE_BADGE_WIDTH, tabs::HORIZONTAL_HEIGHT},
    icons::icon,
    lively::Palette,
    toolbar,
    window::BrowserWindow,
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
        _ => 0.,
    };
    let center_y = toolbar::HEIGHT / 2. + if horizontal { HORIZONTAL_HEIGHT } else { 0. };
    let buttons_bottom = center_y + button_size / 2.;
    let center_x = chip.map_or(buttons_right - button_size / 2. - offset, |chip| {
        chip.center().x.to_f64() as f32
    });
    let widest = match popup {
        Popup::Profile => 340.,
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
                .child(icon("popover-tip-outline", 24., palette.outline).absolute()),
        )
}
