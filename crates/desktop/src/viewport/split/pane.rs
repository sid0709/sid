//! One pane of a split view, as Chrome draws it: the page in a card, a ring round the card that
//! tells the pane in front from the other, and under the ring, hanging from it at its right end, a
//! chip. On the pane in front the chip is a × alone; on the other it names the site of the page, and
//! has its × too.
//!
//! The page itself is a native view over the window, so it is a rectangle with nothing drawn over
//! it: the chip cannot lie in the card's corner as Chrome's does, and hangs under it, in a foot of
//! its own.

use browser_core::{NEW_TAB, Tab, TabId};
use design_tokens::{Fills, Tokens, pane as sizes, radius};
use engine_cef::Viewport;
use gpui::{
    AnyElement, Context, Div, MouseButton, MouseDownEvent, SharedString, Stateful, canvas, div,
    prelude::*, px, relative, rgb,
};

use crate::{
    chrome::{accent, popup::Popup},
    icons::{icon, site_icon},
    lively::Palette,
    window::{BrowserWindow, context_tabs::site},
};

use super::super::{ViewportState, renderer_exit_page};

/// What lies between a pane's ring and its page: the room of the ring (2 px on the pane in front)
/// and the gap after it. The ring is 1 px on the other pane, within the same margin, so the pages
/// do not move as the panes change places.
const MARGIN: f32 = 4.;
/// The foot under a pane's frame, where its chip hangs.
pub(super) const FOOT: f32 = 24.;
/// How far from the frame's end the chip hangs, which keeps it clear of the ring's corner.
const CHIP_INSET: f32 = 20.;
const CHIP_RADIUS: f32 = 10.;
/// The most of its width the site's name takes in the chip.
const NAME_MAX: f32 = 160.;
/// The × in the chip.
const CLOSE: f32 = 18.;

/// The ring's corners, round the page's with `MARGIN` between.
fn frame_radius() -> f32 {
    f32::from(sizes::RADIUS) + MARGIN
}

impl ViewportState {
    /// The pane for the tab `id` at place `index` of the split view: it keeps `ratio` of the width
    /// when it is the first, and the rest when it is the other.
    #[allow(clippy::too_many_arguments)]
    pub(super) fn pane(
        &self,
        index: usize,
        browser: &BrowserWindow,
        tab: &Tab,
        in_front: bool,
        ratio: f32,
        palette: Palette,
        cx: &Context<BrowserWindow>,
    ) -> AnyElement {
        let id = tab.id;
        let layout = self.split_bounds.clone();
        #[cfg(target_os = "linux")]
        let frames = if index == 0 {
            self.frames.clone()
        } else {
            self.split_frames.clone()
        };
        let surface = canvas(
            move |bounds, window, _| {
                let mut panes = layout.get();
                panes[index] = (
                    Some(id),
                    Some(Viewport {
                        x: bounds.origin.x.to_f64().round() as i32,
                        y: bounds.origin.y.to_f64().round() as i32,
                        width: bounds.size.width.to_f64().round().max(1.) as i32,
                        height: bounds.size.height.to_f64().round().max(1.) as i32,
                        scale: window.scale_factor(),
                    }),
                );
                layout.set(panes);
            },
            move |_bounds, _, _window, _| {
                #[cfg(target_os = "linux")]
                frames.paint(_bounds, _window);
            },
        )
        .absolute()
        .size_full();
        let card = card(palette).child(surface);
        let card = if let Some(reason) = tab.renderer_exit {
            card.child(renderer_exit_page(id, reason, palette, cx))
        } else if tab.address == NEW_TAB {
            // A blank pane is drawn here and no page lies over it, so a press anywhere on its card
            // is a press on the pane: it comes to the front and asks for an address.
            card.items_center()
                .justify_center()
                .flex()
                .child(
                    div()
                        .cursor_pointer()
                        .child(crate::locale::t("Enter an address")),
                )
                .on_mouse_down(
                    MouseButton::Left,
                    cx.listener(move |view, _, window, cx| {
                        view.activate(id, window, cx);
                        view.focus_address(window, cx);
                    }),
                )
        } else {
            #[cfg(target_os = "linux")]
            let card = self.bind_input(card, Some(id), cx);
            card
        };
        let width = if index == 0 {
            div().flex_none().w(relative(ratio))
        } else {
            div().flex_1()
        };
        width
            .min_w_0()
            .flex()
            .flex_col()
            .child(framed(card, in_front, palette))
            .child(foot(chip(browser, tab, in_front, palette, cx)))
            .into_any_element()
    }
}

/// The page's card, which the window's native view is laid over.
fn card(palette: Palette) -> Div {
    div()
        .relative()
        .flex_1()
        .min_w_0()
        .min_h_0()
        .rounded(sizes::RADIUS)
        .overflow_hidden()
        .shadow(design_tokens::shadow(Tokens::of(palette.dark).pane_edge))
        .bg(rgb(palette.surface))
}

/// The card inside its ring: bright and 2 px on the pane in front, faint and 1 px on the other.
fn framed(card: Div, in_front: bool, palette: Palette) -> Div {
    let ring = div().absolute().inset_0().rounded(px(frame_radius()));
    let ring = if in_front {
        ring.border_2().border_color(rgb(accent(palette)))
    } else {
        ring.border_1().border_color(rgb(palette.outline))
    };
    div()
        .relative()
        .flex_1()
        .min_h_0()
        .flex()
        .flex_col()
        .p(px(MARGIN))
        .child(ring)
        .child(card)
}

/// The foot under a frame: the chip at its right end.
fn foot(chip: Stateful<Div>) -> Div {
    div()
        .h(px(FOOT))
        .flex_none()
        .flex()
        .justify_end()
        .pr(px(CHIP_INSET))
        .child(chip)
}

/// What the chip is made of before it has anything in it: it hangs from the ring and has the ring's
/// colour and width at its sides and foot, with no top, which is the ring's own edge.
fn chip_shell(id: TabId, in_front: bool, palette: Palette) -> Stateful<Div> {
    let radius = px(CHIP_RADIUS);
    let chip = div()
        .id(("split-chip", id.value()))
        .h_full()
        .min_w_0()
        .flex()
        .items_center()
        .gap(px(6.))
        .pl(px(if in_front { 5. } else { 10. }))
        .pr(px(5.))
        .rounded_bl(radius)
        .rounded_br(radius)
        .border_color(rgb(if in_front {
            accent(palette)
        } else {
            palette.outline
        }));
    if in_front {
        chip.border_l_2().border_r_2().border_b_2()
    } else {
        chip.border_l_1().border_r_1().border_b_1()
    }
}

/// The chip of a pane.
fn chip(
    browser: &BrowserWindow,
    tab: &Tab,
    in_front: bool,
    palette: Palette,
    cx: &Context<BrowserWindow>,
) -> Stateful<Div> {
    let id = tab.id;
    let fills = Fills::of(palette.dark);
    chip_shell(id, in_front, palette)
        .on_mouse_down(
            MouseButton::Right,
            cx.listener(move |view, event: &MouseDownEvent, window, cx| {
                cx.stop_propagation();
                view.show_context(Popup::Tab(id), event.position, window, cx);
            }),
        )
        .when(!in_front, |chip| {
            chip.cursor_pointer()
                .hover(move |style| style.bg(fills.ghost))
                .child(site_mark(browser, tab, palette))
                .child(name(tab, palette))
                .on_click(cx.listener(move |view, _, window, cx| view.show_only(id, window, cx)))
        })
        .child(close(id, palette, fills, cx))
}

/// The × of a chip: it closes the pane's tab, and the other tab stays as a tab of its own.
fn close(id: TabId, palette: Palette, fills: Fills, cx: &Context<BrowserWindow>) -> Stateful<Div> {
    div()
        .id(("split-close", id.value()))
        .size(px(CLOSE))
        .flex_none()
        .flex()
        .items_center()
        .justify_center()
        .rounded(radius::button(CLOSE))
        .cursor_pointer()
        .hover(move |style| style.bg(fills.ghost_cool))
        .child(icon("tab-close", 11., palette.icon))
        .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
        .on_click(cx.listener(move |view, _, window, cx| {
            cx.stop_propagation();
            view.close(id, window, cx);
        }))
}

/// The page's icon: the one it sent, or the site's mark.
fn site_mark(browser: &BrowserWindow, tab: &Tab, palette: Palette) -> AnyElement {
    match browser.favicon(tab) {
        Some(image) => gpui::img(image)
            .size(px(14.))
            .flex_none()
            .rounded(px(4.))
            .into_any_element(),
        None => site_icon(&tab.address, 14., palette.muted, palette.dark),
    }
}

/// The site the page is on, as Chrome names the pane that is not in front, or the page's own label
/// where it has no site.
fn name(tab: &Tab, palette: Palette) -> Div {
    let text: SharedString = site(&tab.address)
        .map(|host| host.trim_start_matches("www.").to_owned())
        .unwrap_or_else(|| tab.label().to_owned())
        .into();
    div()
        .truncate()
        .min_w_0()
        .max_w(px(NAME_MAX))
        .text_size(px(12.))
        .line_height(px(16.))
        .text_color(rgb(palette.ink))
        .child(text)
}

#[cfg(test)]
mod tests;
