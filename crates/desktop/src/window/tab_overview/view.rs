//! How the tab overview is drawn, after Safari's: a quiet bar that keeps the window's own buttons
//! clear, with the count of tabs in its middle, a New Tab button and a Close button; below it a
//! centred grid of page pictures that fills the width. The card the keys or the tab in front pick
//! wears a ring in the accent; hovering a card lifts it and shows its × at the picture's corner;
//! each card's icon and title sit under its picture.

use browser_core::Tab;
use design_tokens::radius;
use gpui::{
    AnyElement, Context, FontWeight, KeyDownEvent, ObjectFit, SharedString, Window, div, img,
    prelude::*, px, rgb, rgba,
};

use super::layout::{self, Grid};
use crate::{
    chrome::{drag_handle, tabs::horizontal_height, window_inset},
    icons::{icon, site_icon},
    keymap::ShowTabOverview,
    lively::{MEDIUM, Palette},
    locale::{phrase, t},
    sidebar::composer::tip,
    window::BrowserWindow,
};

/// How round a picture is, and how far the ring of the picked card stands off it.
const PICTURE_RADIUS: f32 = 12.;
const RING_GAP: f32 = 4.;
const RING_WIDTH: f32 = 3.;

impl BrowserWindow {
    /// Windows: this screen's own colour, for the strip over it that the system's buttons stand on.
    #[cfg(target_os = "windows")]
    pub(in crate::window) fn overview_backdrop(palette: Palette) -> u32 {
        backdrop(palette)
    }

    pub(in crate::window) fn tab_overview_view(
        &mut self,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let palette = self.chrome_palette();
        let accent = crate::chrome::accent(palette);
        let picked = self
            .tab_overview
            .picked
            .or_else(|| self.tabs.active().map(|tab| tab.id));
        let width = f32::from(window.viewport_size().width);
        let grid = layout::grid(width);
        let order = self.tabs.strip_order();
        let cards: Vec<AnyElement> = order
            .iter()
            .filter_map(|id| self.tabs.iter().find(|tab| tab.id == *id))
            .map(|tab| self.overview_card(tab, picked == Some(tab.id), grid, palette, accent, cx))
            .collect();
        let title = if cards.len() == 1 {
            t("1 Tab").to_owned()
        } else {
            phrase("{} Tabs", &[&cards.len()])
        };
        let mut root = div()
            .size_full()
            .flex()
            .flex_col()
            .bg(rgb(backdrop(palette)))
            .text_color(rgb(palette.ink))
            .font_family(design_tokens::text::FAMILY);
        if let Some(focus) = &self.tab_overview.focus {
            root = root.track_focus(focus);
        }
        root.on_key_down(cx.listener(|view, event: &KeyDownEvent, window, cx| {
            view.overview_key(event, window, cx)
        }))
        .on_action(cx.listener(|view, _: &ShowTabOverview, window, cx| {
            view.close_tab_overview(None, window, cx)
        }))
        .child(self.overview_bar(title, window_inset(window), palette, accent, cx))
        .child(
            div()
                .id("tab-overview-grid")
                .flex_1()
                .min_h_0()
                .overflow_y_scroll()
                .pt(px(layout::TOP))
                .pb(px(layout::BOTTOM))
                .child(
                    div()
                        .w(px(grid.span()))
                        .mx_auto()
                        .flex()
                        .flex_wrap()
                        .gap_x(px(layout::GAP_X))
                        .gap_y(px(layout::GAP_Y))
                        .children(cards),
                ),
        )
        .into_any_element()
    }

    /// The bar across the top: it moves the window like a title bar, leaves the window's buttons
    /// their place, and lines its middle up with theirs.
    fn overview_bar(
        &self,
        title: String,
        inset: f32,
        palette: Palette,
        accent: u32,
        cx: &mut Context<Self>,
    ) -> impl IntoElement {
        let new_tab = div()
            .id("tab-overview-new")
            .size(px(30.))
            .flex_none()
            .flex()
            .items_center()
            .justify_center()
            .rounded(radius::button(30.))
            .hover(|button| button.bg(rgb(veil(palette))))
            .cursor_pointer()
            .child(icon("plus", 15., palette.ink))
            .tooltip(tip(t("New Tab"), palette))
            .on_click(cx.listener(|view, _, window, cx| {
                view.close_tab_overview(None, window, cx);
                view.new_tab(window, cx);
            }));
        let done = div()
            .id("tab-overview-done")
            .h(px(28.))
            .px(px(14.))
            .flex_none()
            .flex()
            .items_center()
            .rounded(radius::button(28.))
            .bg(rgb(accent))
            .shadow(palette.button_lift(accent, 0.28))
            .hover(|button| button.opacity(0.9))
            .cursor_pointer()
            .text_size(px(13.))
            .font_weight(FontWeight::SEMIBOLD)
            .text_color(rgb(0xffffff))
            .child(t("Close"))
            .on_click(cx.listener(|view, _, window, cx| view.close_tab_overview(None, window, cx)));
        div()
            .relative()
            .h(px(horizontal_height()))
            .flex_none()
            .child(drag_handle().absolute().inset_0())
            .child(
                div()
                    .absolute()
                    .inset_0()
                    .flex()
                    .items_center()
                    .justify_center()
                    .text_size(px(13.))
                    .font_weight(FontWeight::SEMIBOLD)
                    .text_color(rgb(palette.ink))
                    .child(title),
            )
            .child(
                div()
                    .absolute()
                    .top_0()
                    .bottom_0()
                    .right(px(16.))
                    .left(px(inset.max(16.)))
                    .flex()
                    .items_center()
                    .justify_end()
                    .gap(px(8.))
                    .child(new_tab)
                    .child(done),
            )
    }

    fn overview_card(
        &self,
        tab: &Tab,
        picked: bool,
        grid: Grid,
        palette: Palette,
        accent: u32,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let id = tab.id;
        let hover: SharedString = format!("tab-overview-hover-{}", id.value()).into();
        let picture_height = grid.picture_height();
        let picture = match self.overview_picture(tab) {
            Some(image) => img(image)
                .size_full()
                .object_fit(ObjectFit::Cover)
                .into_any_element(),
            None => div()
                .size_full()
                .flex()
                .items_center()
                .justify_center()
                .bg(rgb(palette.wash))
                .child(
                    div()
                        .size(px(64.))
                        .flex()
                        .items_center()
                        .justify_center()
                        .rounded(px(16.))
                        .bg(rgb(palette.surface))
                        .shadow(palette.tab_lift())
                        .child(site_icon(&tab.address, 34., palette.muted, palette.dark)),
                )
                .into_any_element(),
        };
        let close = div()
            .id(("tab-overview-close", id.value()))
            .absolute()
            .top(px(8.))
            .left(px(8.))
            .size(px(24.))
            .flex()
            .items_center()
            .justify_center()
            .rounded(radius::button(24.))
            .bg(rgba(0x1c1c1ee0))
            .border_1()
            .border_color(rgba(0xffffff2e))
            .opacity(0.)
            .group_hover(hover.clone(), |close| close.opacity(1.))
            .hover(|close| close.bg(rgba(0x000000f0)))
            .cursor_pointer()
            .child(icon("close", 11., 0xffffff))
            .tooltip(tip(t("Close Tab"), palette))
            .on_click(cx.listener(move |view, _, window, cx| {
                cx.stop_propagation();
                view.close_tabs(&[id], window, cx);
                cx.notify();
            }));
        let frame = div()
            .relative()
            .w_full()
            .h(px(picture_height))
            .rounded(px(PICTURE_RADIUS))
            .overflow_hidden()
            .bg(rgb(palette.surface))
            .border_1()
            .border_color(rgba(if palette.dark { 0xffffff1a } else { 0x0000000f }))
            .shadow(palette.panel_lift())
            .child(picture)
            .child(close);
        // The ring stands off the picture, as Safari's does, and takes no room when it is not
        // there: an unpicked card keeps the same transparent border.
        let ring = div()
            .p(px(RING_GAP - RING_WIDTH + 1.))
            .rounded(px(PICTURE_RADIUS + RING_GAP))
            .border(px(RING_WIDTH))
            .border_color(if picked {
                rgb(accent).into()
            } else {
                gpui::transparent_black()
            })
            .child(frame);
        let small_icon = match self.favicon(tab) {
            Some(image) => img(image).size(px(14.)).flex_none().into_any_element(),
            None => site_icon(&tab.address, 14., palette.muted, palette.dark),
        };
        div()
            .id(("tab-overview-card", id.value()))
            .group(hover)
            .w(px(grid.card))
            .flex()
            .flex_col()
            .gap(px(8.))
            .cursor_pointer()
            .on_click(
                cx.listener(move |view, _, window, cx| {
                    view.close_tab_overview(Some(id), window, cx)
                }),
            )
            .child(ring)
            .child(
                div()
                    .px(px(RING_GAP + 6.))
                    .flex()
                    .items_center()
                    .justify_center()
                    .gap(px(6.))
                    .child(small_icon)
                    .child(
                        div()
                            .min_w_0()
                            .truncate()
                            .text_size(px(12.5))
                            .font_weight(if picked { FontWeight::SEMIBOLD } else { MEDIUM })
                            .text_color(rgb(if picked { palette.ink } else { palette.muted }))
                            .child(tab.label().to_owned()),
                    ),
            )
            .into_any_element()
    }

    fn overview_key(&mut self, event: &KeyDownEvent, window: &mut Window, cx: &mut Context<Self>) {
        let key = &event.keystroke;
        if key.modifiers.modified() {
            return;
        }
        match key.key.as_str() {
            "escape" => self.close_tab_overview(None, window, cx),
            "enter" => {
                let picked = self.tab_overview.picked;
                self.close_tab_overview(picked, window, cx);
            }
            "left" => self.pick_in_overview(-1, cx),
            "right" => self.pick_in_overview(1, cx),
            _ => return,
        }
        cx.stop_propagation();
    }
}

/// The plane behind the cards: a step deeper than the window's canvas, so white pages stand out
/// on it in light mode and dark ones in dark mode.
fn backdrop(palette: Palette) -> u32 {
    if palette.dark { 0x0f0f11 } else { 0xe9e9ed }
}

/// A button's hover: a soft wash over the backdrop.
fn veil(palette: Palette) -> u32 {
    if palette.dark { 0x26262b } else { 0xdcdce1 }
}
