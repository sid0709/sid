mod pane;

use browser_core::TabId;
use engine_cef::Viewport;
use gpui::{
    AnyElement, Context, CursorStyle, Div, DragMoveEvent, Window, div, prelude::*, px, rgb,
};

use crate::{lively::Palette, window::BrowserWindow};

use super::ViewportState;

/// The narrowest a page of a split view is dragged to, as a share of the width.
const NARROWEST: f32 = 0.2;

/// How wide the bar between the two panes of a split view is: the room the ring of each pane
/// leaves, which is where the bar is dragged by.
const DIVIDER_WIDTH: f32 = 8.;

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

    /// The two pages traded sides: each keeps the width it had, now on the other side.
    pub(crate) fn flip_split_ratio(&self) {
        self.set_split_ratio(1. - self.split_ratio());
    }

    #[allow(clippy::too_many_arguments)]
    pub(super) fn render_split(
        &self,
        browser: &BrowserWindow,
        left: TabId,
        right: TabId,
        page_width: f32,
        palette: Palette,
        window: &Window,
        cx: &Context<BrowserWindow>,
    ) -> Div {
        let active = browser.tabs.active().map(|tab| tab.id);
        let ratio = self.split_ratio();
        let mut panes: Vec<AnyElement> = [left, right]
            .into_iter()
            .enumerate()
            .filter_map(|(index, id)| {
                let tab = browser.tabs.iter().find(|tab| tab.id == id)?;
                Some(self.pane(
                    index,
                    browser,
                    tab,
                    active == Some(id),
                    (ratio, page_width),
                    palette,
                    window,
                    cx,
                ))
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

/// The bar between the two panes of a split view, which drags to share the width otherwise. It
/// stands as high as the panes' frames, with the feet under them left out (where they have any), and
/// shows its handle where it is held.
fn divider(palette: Palette) -> impl IntoElement {
    div()
        .id("split-divider")
        .w(px(DIVIDER_WIDTH))
        .h_full()
        .flex_none()
        .flex()
        .items_center()
        .justify_center()
        .pb(px(pane::foot_height()))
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

    #[test]
    fn trading_sides_keeps_the_width_of_each_page() {
        let viewport = ViewportState::default();
        viewport.flip_split_ratio();
        assert_eq!(viewport.split_ratio(), 0.5);
        viewport.set_split_ratio(0.7);
        viewport.flip_split_ratio();
        assert!((viewport.split_ratio() - 0.3).abs() < 1e-6);
        viewport.flip_split_ratio();
        assert!((viewport.split_ratio() - 0.7).abs() < 1e-6);
    }
}
