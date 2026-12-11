use browser_core::{NEW_TAB, TabId};
use engine_cef::Viewport;
use gpui::{
    AnyElement, Context, CursorStyle, Div, DragMoveEvent, Window, canvas, div, prelude::*, px,
    relative, rgb,
};

use crate::{lively::Palette, window::BrowserWindow};

use super::ViewportState;

/// The narrowest a page of a split view is dragged to, as a share of the width.
const NARROWEST: f32 = 0.2;

/// What a drag of the divider between the two pages of a split view carries; it draws nothing.
pub(crate) struct SplitDivider;

impl Render for SplitDivider {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        div()
    }
}

impl ViewportState {
    pub(crate) fn bounds_for(&self, id: TabId) -> Option<Viewport> {
        let panes = self.split_bounds.get();
        if panes[0].0.is_none() && panes[1].0.is_none() {
            return self.bounds();
        }
        panes
            .into_iter()
            .find_map(|(tab, bounds)| (tab == Some(id)).then_some(bounds).flatten())
    }

    /// Where the page is drawn in the window: the page, or both pages of a split view together.
    pub(crate) fn page_area(&self) -> Option<Viewport> {
        let panes = self.split_bounds.get();
        let (Some(first), Some(second)) = (panes[0].1, panes[1].1) else {
            return self.bounds();
        };
        let left = first.x.min(second.x);
        let top = first.y.min(second.y);
        let right = (first.x + first.width).max(second.x + second.width);
        let bottom = (first.y + first.height).max(second.y + second.height);
        Some(Viewport {
            x: left,
            y: top,
            width: right - left,
            height: bottom - top,
            scale: first.scale,
        })
    }

    /// The left page's share of a split view's width.
    fn split_ratio(&self) -> f32 {
        match self.split_ratio.get() {
            0. => 0.5,
            ratio => ratio,
        }
    }

    /// The divider was dragged to `ratio` of the width: the pages follow, never narrower than a
    /// fifth of it.
    pub(crate) fn set_split_ratio(&self, ratio: f32) {
        if ratio.is_finite() {
            self.split_ratio.set(ratio.clamp(NARROWEST, 1. - NARROWEST));
        }
    }

    pub(super) fn render_split(
        &self,
        browser: &BrowserWindow,
        left: TabId,
        right: TabId,
        palette: Palette,
        cx: &Context<BrowserWindow>,
    ) -> Div {
        let active = browser.tabs.active().map(|tab| tab.id);
        let ratio = self.split_ratio();
        let mut panes: Vec<AnyElement> = [left, right]
            .into_iter()
            .enumerate()
            .filter_map(|(index, id)| {
                let tab = browser.tabs.iter().find(|tab| tab.id == id)?;
                let selected = active == Some(id);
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
                let pane = if index == 0 {
                    div().flex_none().w(relative(ratio))
                } else {
                    div().flex_1()
                };
                let pane = pane
                    .min_w_0()
                    .relative()
                    .overflow_hidden()
                    .rounded(px(14.))
                    .border_1()
                    .border_color(rgb(if selected {
                        palette.accent.unwrap_or(crate::lively::ACCENT)
                    } else {
                        palette.line
                    }))
                    .bg(rgb(palette.plate))
                    .child(surface);
                if let Some(reason) = tab.renderer_exit {
                    Some(
                        pane.child(super::renderer_exit_page(id, reason, palette, cx))
                            .into_any_element(),
                    )
                } else if tab.address == NEW_TAB {
                    Some(
                        pane.items_center()
                            .justify_center()
                            .flex()
                            .child(
                                div()
                                    .id(("split-address", id.value()))
                                    .cursor_pointer()
                                    .child(crate::locale::t("Enter an address"))
                                    .on_click(cx.listener(move |view, _, window, cx| {
                                        view.activate(id, window, cx);
                                        view.focus_address(window, cx);
                                    })),
                            )
                            .into_any_element(),
                    )
                } else {
                    #[cfg(target_os = "linux")]
                    let pane = self.bind_input(pane, Some(id), cx);
                    Some(pane.into_any_element())
                }
            })
            .collect();
        if panes.len() == 2 {
            panes.insert(1, divider(palette).into_any_element());
        }
        div()
            .flex()
            .flex_1()
            .min_h_0()
            .track_focus(&browser.page_focus)
            .on_drag_move::<SplitDivider>(cx.listener(
                |view, event: &DragMoveEvent<SplitDivider>, _, cx| {
                    let bounds = event.bounds;
                    let width = f32::from(bounds.size.width);
                    if width > 1. {
                        let at = f32::from(event.event.position.x - bounds.origin.x) / width;
                        view.viewport.set_split_ratio(at);
                        cx.notify();
                    }
                },
            ))
            .children(panes)
    }
}

/// The bar between the two pages of a split view, which drags to share the width otherwise.
fn divider(palette: Palette) -> impl IntoElement {
    div()
        .id("split-divider")
        .w(px(5.))
        .h_full()
        .flex_none()
        .flex()
        .items_center()
        .justify_center()
        .cursor(CursorStyle::ResizeLeftRight)
        .on_drag(SplitDivider, |_, _, _, cx| cx.new(|_| SplitDivider))
        .child(
            div()
                .w(px(3.))
                .h(px(36.))
                .rounded_full()
                .bg(rgb(palette.outline)),
        )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_divider_shares_the_width_but_leaves_each_page_a_fifth() {
        let viewport = ViewportState::default();
        assert_eq!(viewport.split_ratio(), 0.5);
        viewport.set_split_ratio(0.65);
        assert_eq!(viewport.split_ratio(), 0.65);
        viewport.set_split_ratio(0.05);
        assert_eq!(viewport.split_ratio(), NARROWEST);
        viewport.set_split_ratio(1.4);
        assert_eq!(viewport.split_ratio(), 1. - NARROWEST);
        viewport.set_split_ratio(f32::NAN);
        assert_eq!(viewport.split_ratio(), 1. - NARROWEST);
    }
}
