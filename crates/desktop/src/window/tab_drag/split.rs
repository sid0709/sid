//! Splitting the window by dragging a tab, as in Chrome, Edge, Firefox, Brave and Arc: a tab
//! dragged out of the strip and over the left or right edge of the page shows where it would go,
//! and let go there it takes that side of a split view beside the tab in front. The tab in front
//! dragged itself goes beside its neighbour in the strip.
//!
//! The pointer is the window's all along: the drag began in Sid's own window, which keeps the
//! mouse until the button is let go, even over a page. What is drawn over the page cuts the page
//! open there (`ViewportState::capture_overlay`), as a menu over the page does.

use browser_core::TabId;
use gpui::{AnyElement, Context, Pixels, Point, Window, div, prelude::*, px, rgb, rgba};

use super::maths::{self, SplitSide};
use crate::{icons::icon, lively::Palette, locale::t, window::BrowserWindow};

impl BrowserWindow {
    /// The side of the page a release of `carried` at `pointer` takes, when it would split.
    pub(super) fn split_side_at(
        &self,
        carried: &[TabId],
        pointer: Point<Pixels>,
    ) -> Option<SplitSide> {
        let [tab] = carried else {
            return None;
        };
        if self.full_agent || self.tab_overview.is_open() || self.web_app.is_some() {
            return None;
        }
        if self.carried_in().is_some() {
            // The tab is in the window that follows the pointer: it would come back beside the
            // tab in front.
            self.tabs.active().filter(|front| !front.pinned)?;
        } else {
            self.split_other(*tab)?;
        }
        let page = self.viewport.page_area()?;
        // Carried in a window that goes with the pointer, the tab splits only at the very edges.
        let edge = match self.carried_in() {
            Some(_) => maths::CARRIED_SPLIT_EDGE,
            None => maths::SPLIT_EDGE,
        };
        maths::split_side_within(
            (
                page.x as f32,
                page.y as f32,
                page.width as f32,
                page.height as f32,
            ),
            pointer,
            edge,
        )
    }

    /// The tab a dragged tab is paired with: the tab in front, or, when the dragged tab is the one
    /// in front, its neighbour in the strip (the one before it, else the one after).
    fn split_other(&self, dragged: TabId) -> Option<TabId> {
        let unpinned = |id: TabId| self.tabs.iter().any(|tab| tab.id == id && !tab.pinned);
        if !unpinned(dragged) {
            return None;
        }
        let active = self.tabs.active()?.id;
        if active != dragged {
            return unpinned(active).then_some(active);
        }
        let order = self.tabs.strip_order();
        let at = order.iter().position(|id| *id == dragged)?;
        order[..at]
            .iter()
            .rev()
            .chain(&order[at + 1..])
            .copied()
            .find(|id| unpinned(*id))
    }

    /// A tab let go over an edge of the page: the window is split, the tab on that side and in
    /// front.
    pub(super) fn split_by_drop(
        &mut self,
        tab: TabId,
        side: SplitSide,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let Some(other) = self.split_other(tab) else {
            return;
        };
        let (left, right) = match side {
            SplitSide::Left => (tab, other),
            SplitSide::Right => (other, tab),
        };
        self.tabs.pair(left, right);
        super::drag::note(&format!(
            "split view: a tab dropped at the page's {side:?} edge, paired: {}",
            self.tabs.split_partner(tab) == Some(other)
        ));
        self.activate(tab, window, cx);
        cx.notify();
    }

    /// Where a tab let go now would go, drawn over that half of the page while a drag would split.
    pub(in crate::window) fn split_drop_zone(&self, palette: Palette) -> Option<AnyElement> {
        let side = self.tab_drag.active.as_ref()?.split?;
        let page = self.viewport.page_area()?;
        let half = page.width as f32 / 2.;
        let left = page.x as f32
            + match side {
                SplitSide::Left => 0.,
                SplitSide::Right => half,
            };
        let accent = crate::chrome::accent(palette);
        Some(
            div()
                .absolute()
                .left(px(left))
                .top(px(page.y as f32))
                .w(px(half))
                .h(px(page.height as f32))
                .p(px(6.))
                .child(self.viewport.capture_overlay(14, &[]))
                .child(
                    div()
                        .size_full()
                        .rounded(px(14.))
                        .border_2()
                        .border_color(rgb(accent))
                        .bg(rgba(accent << 8 | 0x30))
                        .flex()
                        .flex_col()
                        .items_center()
                        .justify_center()
                        .gap(px(8.))
                        .child(icon("split", 28., accent))
                        .child(
                            div()
                                .text_size(px(13.))
                                .text_color(rgb(palette.ink))
                                .child(t("Open in Split View")),
                        ),
                )
                .into_any_element(),
        )
    }
}
