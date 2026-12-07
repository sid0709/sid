//! Dragging tabs, in the strip across the top and in the sidebar.
//!
//! The strips draw the tabs and tell the window where each one went ([`TabRects`]). A press on a
//! tab picks it (see `tab_actions.rs`), and the pointer moving on with the button down makes a drag
//! of the tab, or of all the picked tabs when the tab is one of them. While it goes on the window
//! works out where a release would put the tabs ([`maths::slot`]) and the strip shows a line there.
//! A release near the strip puts the tabs there; far from it takes them out of the strip, into
//! the window of another strip they are over, or into a window of their own (`tab_transfer.rs`).
//! Escape ends the drag with nothing moved.

pub(crate) mod maths;

use std::{cell::Cell, cell::RefCell, rc::Rc, time::Duration};

use browser_core::{DropAt, TabId};
use gpui::{
    AnyElement, Bounds, Canvas, Context, DragMoveEvent, IntoElement as _, Pixels, Point,
    ScrollHandle, Styled as _, Timer, Window, WindowHandle, canvas, point, px,
};

pub(crate) use maths::Axis;
use maths::Placed;

use super::{BrowserWindow, screen};
use crate::chrome::tabs::{DraggedTab, DraggingTab};

/// How often a strip scrolls while a tab is held at its end.
const TICK: Duration = Duration::from_millis(16);

/// Where the strips drew things in the last frame, which the drag finds its place by. Clones
/// share what they hold: the strips draw into one, and the window reads it.
#[derive(Clone, Default)]
pub(crate) struct TabRects {
    tabs: Rc<RefCell<Vec<Placed>>>,
    strip: Rc<Cell<Option<Bounds<Pixels>>>>,
    viewport: Rc<Cell<Option<Bounds<Pixels>>>>,
    /// The tabs that are not pinned, in the order the sidebar's list shows them, when it was drawn.
    listed: Rc<RefCell<Vec<TabId>>>,
    /// What scrolls the sidebar's list, when that is what `viewport` is the part of.
    scroller: Rc<RefCell<Option<ScrollHandle>>>,
    /// The strip drawn is the one across the top of the window.
    across: Rc<Cell<bool>>,
}

impl TabRects {
    /// A frame is about to be drawn: what the last one said is out of date.
    pub(crate) fn begin_frame(&self) {
        self.tabs.borrow_mut().clear();
        self.strip.set(None);
        self.viewport.set(None);
        self.listed.borrow_mut().clear();
        *self.scroller.borrow_mut() = None;
        self.across.set(false);
    }

    /// The part of a strip that scrolls is a list, which this scrolls: top to bottom.
    pub(crate) fn note_scroller(&self, scroll: &ScrollHandle) {
        *self.scroller.borrow_mut() = Some(scroll.clone());
    }

    /// The sidebar's list tells in what order it shows the tabs that are not pinned: it keeps
    /// the tabs of a group together, and the tabs not seen since a day ago under the others.
    pub(crate) fn note_listed(&self, ids: Vec<TabId>) {
        *self.listed.borrow_mut() = ids;
    }

    /// A part of a tab, as big as the tab, that tells where the tab was drawn. A tab that is
    /// scrolled out of its list is nowhere to drop on, and is not told.
    pub(crate) fn tab(&self, id: TabId, axis: Axis) -> AnyElement {
        let tabs = self.tabs.clone();
        canvas(
            move |bounds, window, _| {
                let seen = bounds.intersect(&window.content_mask().bounds);
                if seen.size.width > px(0.) && seen.size.height > px(0.) {
                    tabs.borrow_mut().push(Placed { id, bounds, axis });
                }
            },
            |_, _, _, _| {},
        )
        .absolute()
        .size_full()
        .into_any_element()
    }

    /// A part of a strip, to be made as big as the strip: tabs dragged near it are dropped into it.
    pub(crate) fn strip(&self) -> Canvas<()> {
        let strip = self.strip.clone();
        canvas(move |bounds, _, _| strip.set(Some(bounds)), |_, _, _, _| {})
    }

    /// The same for the strip across the top of the window, from which a tab is taken out sooner.
    pub(crate) fn strip_across(&self) -> Canvas<()> {
        let (strip, across) = (self.strip.clone(), self.across.clone());
        canvas(
            move |bounds, _, _| {
                strip.set(Some(bounds));
                across.set(true);
            },
            |_, _, _, _| {},
        )
    }

    /// A part of a strip, to be made as big as the part that scrolls: a tab held at its ends
    /// scrolls it.
    pub(crate) fn viewport(&self) -> Canvas<()> {
        let viewport = self.viewport.clone();
        canvas(
            move |bounds, _, _| viewport.set(Some(bounds)),
            |_, _, _, _| {},
        )
    }

    fn placed(&self) -> Vec<Placed> {
        self.tabs.borrow().clone()
    }
}

/// Which edge of a tab the line that shows where a drop lands is drawn on.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Edge {
    Before,
    After,
}

/// What a tab is drawn with beyond itself: whether it is picked, whether it is being carried, the
/// line of the drop that lands on it, and where it tells the window it was drawn.
#[derive(Clone)]
pub(crate) struct Look {
    pub picked: bool,
    pub carried: bool,
    pub edge: Option<Edge>,
    pub rects: TabRects,
    pub axis: Axis,
}

/// A press on a tab, until the button is let go: a click, or the start of a drag.
struct Press {
    tab: TabId,
    at: Point<Pixels>,
    /// The press was on a tab that is one of several picked, which a click on it ends.
    in_selection: bool,
}

/// The drag that is going on.
struct Active {
    grab: TabId,
    carried: Vec<TabId>,
    started: Point<Pixels>,
    in_selection: bool,
    /// Where a release would put the carried tabs, when the pointer is near the strip.
    drop: Option<DropAt>,
    /// The pointer is too far from the strip: a release takes the tabs out of it.
    away: bool,
    /// Something else took the drop (a workspace's button), which is all that happens.
    consumed: bool,
    ticking: bool,
    /// The other window whose strip shows where the tabs would land, while the pointer is over it.
    over: Option<WindowHandle<BrowserWindow>>,
}

#[derive(Default)]
pub(crate) struct TabDrag {
    pub(crate) rects: TabRects,
    press: Option<Press>,
    active: Option<Active>,
    /// The tabs a folder of bookmarks is being named for, when it is for some and not for all.
    pub(crate) bookmark_only: Vec<TabId>,
    /// What scrolls the sidebar's list of tabs, and what scrolls the collapsed sidebar's.
    pub(crate) rail_scroll: ScrollHandle,
    pub(crate) collapsed_scroll: ScrollHandle,
    /// Where tabs dragged from another window would land in this one, while the pointer is over it.
    remote: Option<DropAt>,
}

impl TabDrag {
    pub(crate) fn begin_frame(&self) {
        self.rects.begin_frame();
    }
}

impl BrowserWindow {
    /// How a tab is drawn beyond itself.
    pub(crate) fn tab_look(&self, id: TabId, axis: Axis) -> Look {
        let drag = self.tab_drag.active.as_ref();
        let edge = drag
            .and_then(|drag| drag.drop)
            .or(self.tab_drag.remote)
            .filter(|at| at.tab() == id)
            .map(|at| match at {
                DropAt::Before(_) => Edge::Before,
                DropAt::After(_) => Edge::After,
            });
        Look {
            picked: self.tabs.is_selected(id),
            carried: drag.is_some_and(|drag| drag.carried.contains(&id)),
            edge,
            rects: self.tab_drag.rects.clone(),
            axis,
        }
    }

    /// The tabs in the order they are shown in, for a range picked from one to another: the
    /// strip's order, or the sidebar's when its list is on show.
    pub(super) fn shown_tab_order(&self) -> Vec<TabId> {
        let strip = self.tabs.strip_order();
        let listed = self.tab_drag.rects.listed.borrow();
        if listed.is_empty() {
            return strip;
        }
        let pinned = |id: &TabId| self.tabs.iter().any(|tab| tab.id == *id && tab.pinned);
        let mut order: Vec<TabId> = strip.iter().copied().filter(pinned).collect();
        for id in listed.iter().chain(&strip) {
            // A tab opened since the list was drawn comes last, from the strip.
            if strip.contains(id) && !order.contains(id) {
                order.push(*id);
            }
        }
        order
    }

    /// A press on a tab: the start of a click or of a drag.
    pub(super) fn note_press(&mut self, tab: TabId, at: Point<Pixels>, in_selection: bool) {
        // A drag that was never let go of, by a release this window did not see, ends here.
        self.tab_drag.active = None;
        self.tab_drag.remote = None;
        self.tab_drag.press = Some(Press {
            tab,
            at,
            in_selection,
        });
    }

    /// The click that ends a press on a picked tab, which ends the picking. Returns whether the
    /// press was one.
    pub(super) fn end_press(&mut self, tab: TabId) -> Option<bool> {
        let press = self.tab_drag.press.take()?;
        Some(press.tab == tab && press.in_selection)
    }

    /// The pointer moved far enough on a tab for a drag to begin. Returns how many tabs it carries.
    pub(crate) fn begin_tab_drag(&mut self, grab: TabId, cx: &mut Context<Self>) -> usize {
        let carried = self.tabs.targets(grab);
        super::drag::note(&format!("{} tab(s) are being dragged", carried.len()));
        let press = self.tab_drag.press.take();
        let started = press.as_ref().map_or(Point::default(), |press| press.at);
        let in_selection = press.is_some_and(|press| press.in_selection);
        self.tab_drag.active = Some(Active {
            grab,
            carried: carried.clone(),
            started,
            in_selection,
            drop: None,
            away: false,
            consumed: false,
            ticking: false,
            over: None,
        });
        self.hide_tab_preview(cx);
        // The keyboard is the window's, so that Escape reaches it, and not the page's.
        self.engine.focus(false);
        cx.notify();
        carried.len()
    }

    /// The pointer moved with a tab dragged: where a release would put it.
    pub(crate) fn tab_drag_moved(
        &mut self,
        event: &DragMoveEvent<DraggedTab>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if self.tab_drag.active.is_none() {
            return;
        }
        if self.tab_drag.active.as_mut().is_some_and(|drag| {
            let first = !drag.ticking;
            drag.ticking = true;
            first
        }) {
            self.scroll_while_dragging(window, cx);
        }
        if self.aim_drop(event.event.position) {
            cx.notify();
        }
        self.aim_remote(window, cx);
    }

    /// While the pointer is away from this window's strip and over the strip of another window of
    /// the profile, that window shows where the tabs would land.
    fn aim_remote(&mut self, window: &Window, cx: &mut Context<Self>) {
        let Some(drag) = self.tab_drag.active.as_ref() else {
            return;
        };
        let (previous, away) = (drag.over, drag.away);
        let found = (away && !self.kind.is_private())
            .then(|| screen::pointer_now(window))
            .flatten()
            .and_then(|screen| self.strip_under(screen, window, cx));
        let same = previous.map(|handle| handle.window_id())
            == found.as_ref().map(|(handle, _)| handle.window_id());
        if !same {
            forget_remote(previous, cx);
        }
        if let Some((handle, at)) = found {
            let _ = handle.update(cx, |browser, _, cx| {
                if browser.tab_drag.remote != at {
                    browser.tab_drag.remote = at;
                    cx.notify();
                }
            });
        }
        if let Some(drag) = self.tab_drag.active.as_mut() {
            drag.over = found.map(|(handle, _)| handle);
        }
    }

    /// Works out where a release at `pointer` would put the carried tabs. Returns whether that
    /// is another answer than before.
    fn aim_drop(&mut self, pointer: Point<Pixels>) -> bool {
        let Some(drag) = self.tab_drag.active.as_ref() else {
            return false;
        };
        let (drop, away) = match self.tab_drag.rects.strip.get() {
            _ if !maths::is_drag(drag.started, pointer) => (None, false),
            Some(strip) if maths::in_reach(strip, pointer, self.tab_drag.rects.across.get()) => (
                // The place the tabs would really land in, with the pinned tabs kept in front.
                maths::slot(&self.tab_drag.rects.placed(), &drag.carried, pointer)
                    .and_then(|at| self.tabs.landing(&drag.carried, at)),
                false,
            ),
            Some(_) => (None, true),
            None => (None, false),
        };
        let changed = drag.drop != drop || drag.away != away;
        if let Some(drag) = self.tab_drag.active.as_mut() {
            drag.drop = drop;
            drag.away = away;
        }
        changed
    }

    /// Scrolls the strip while a tab is held at one of its ends, a step at a time, until the drag
    /// is over.
    fn scroll_while_dragging(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        cx.spawn_in(window, async move |view, cx| {
            loop {
                Timer::after(TICK).await;
                let more = view.update_in(cx, |browser, window, cx| {
                    browser.tab_drag_tick(window.mouse_position(), cx)
                });
                if !matches!(more, Ok(true)) {
                    break;
                }
            }
        })
        .detach();
    }

    fn tab_drag_tick(&mut self, pointer: Point<Pixels>, cx: &mut Context<Self>) -> bool {
        if self.tab_drag.active.is_none() || !cx.has_active_drag() {
            return false;
        }
        let rects = &self.tab_drag.rects;
        if let (Some(viewport), Some(strip)) = (rects.viewport.get(), rects.strip.get())
            && maths::in_reach(strip, pointer, rects.across.get())
        {
            // The sidebar's list scrolls down, the strip across the top scrolls along.
            let list = rects.scroller.borrow().clone();
            let step = match &list {
                Some(_) => maths::scroll_step(
                    f32::from(pointer.y),
                    f32::from(viewport.top()),
                    f32::from(viewport.bottom()),
                ),
                None => maths::scroll_step(
                    f32::from(pointer.x),
                    f32::from(viewport.left()),
                    f32::from(viewport.right()),
                ),
            };
            let moved = match &list {
                Some(list) => step != 0. && scroll_down_by(list, step),
                None => step != 0. && self.horizontal_tab_scroll.scroll_by(step),
            };
            if moved {
                self.aim_drop(pointer);
                cx.notify();
            }
        }
        true
    }

    /// Escape during a drag: the tabs stay where they are.
    pub(crate) fn cancel_tab_drag(&mut self, window: &mut Window, cx: &mut Context<Self>) -> bool {
        let drag = self.tab_drag.active.take();
        let was = drag.is_some();
        self.tab_drag.press = None;
        forget_remote(drag.and_then(|drag| drag.over), cx);
        if was {
            DraggingTab::take(cx);
            cx.stop_active_drag(window);
            self.focus_page(window);
            cx.notify();
        }
        was
    }

    /// Something else (a workspace's button) took the tabs that were dropped.
    pub(crate) fn tab_drop_taken(&mut self) {
        if let Some(drag) = self.tab_drag.active.as_mut() {
            drag.consumed = true;
        }
    }

    /// The pointer was let go with a tab dragged, at `pointer` in this window and at `screen` on
    /// the screen, where the platform says so.
    pub(crate) fn end_tab_drag(
        &mut self,
        pointer: Point<Pixels>,
        screen: Option<Point<Pixels>>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.tab_drag.press = None;
        let Some(drag) = self.tab_drag.active.take() else {
            return;
        };
        forget_remote(drag.over, cx);
        self.focus_page(window);
        cx.notify();
        if drag.consumed {
            return;
        }
        // Where the pointer is now, which may not be where it was when it last moved.
        self.tab_drag.active = Some(drag);
        self.aim_drop(pointer);
        let Some(drag) = self.tab_drag.active.take() else {
            return;
        };
        super::drag::note(&format!(
            "tabs let go: in the strip {}, dropped at {:?}, taken out {}",
            !drag.away, drag.drop, drag.away
        ));
        if !maths::is_drag(drag.started, pointer) {
            // A click that moved a little: what a click on a picked tab does.
            if drag.in_selection {
                self.show_only(drag.grab, window, cx);
            }
            return;
        }
        if !drag.away {
            if let Some(at) = drag.drop
                && self.tabs.move_tabs(&drag.carried, at)
            {
                cx.notify();
            }
            return;
        }
        self.leave_strip(drag.carried, screen, window, cx);
    }

    /// Where a tab dropped at `local`, in this window's own measure, would land, if it is over this
    /// window's strip. For a window that tabs are dragged into from another.
    pub(super) fn drop_target(&self, local: Point<Pixels>) -> Option<Option<DropAt>> {
        let strip = self.tab_drag.rects.strip.get()?;
        maths::over_strip(strip, local)
            .then(|| maths::slot(&self.tab_drag.rects.placed(), &[], local))
    }
}

/// Scrolls a list down by `delta` px (up when negative). Returns whether it moved.
fn scroll_down_by(list: &ScrollHandle, delta: f32) -> bool {
    let furthest = f32::from(list.max_offset().height).max(0.);
    let offset = -f32::from(list.offset().y);
    let next = (offset + delta).clamp(0., furthest);
    if (next - offset).abs() < 0.01 {
        return false;
    }
    list.set_offset(point(list.offset().x, px(-next)));
    true
}

/// The other window stops showing where tabs dragged from this one would land.
fn forget_remote(over: Option<WindowHandle<BrowserWindow>>, cx: &mut Context<BrowserWindow>) {
    if let Some(handle) = over {
        let _ = handle.update(cx, |browser, _, cx| {
            browser.tab_drag.remote = None;
            cx.notify();
        });
    }
}

/// Where on the screen a window of its own, for tabs let go at `screen`, starts: the pointer lands
/// over the first of its tabs.
pub(super) fn new_window_origin(screen: Point<Pixels>) -> Point<Pixels> {
    point(screen.x - px(90.), screen.y - px(22.))
}

#[cfg(test)]
mod tests {
    use browser_core::Tabs;
    use gpui::{
        AnyElement, Bounds, Context, Render, TestAppContext, Window, div, point, prelude::*, px,
        size,
    };

    use super::*;

    /// A view that draws what a test gives it: a list that scrolls needs a view to be drawn in.
    struct Harness(Box<dyn Fn() -> AnyElement>);

    impl Render for Harness {
        fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
            (self.0)()
        }
    }

    /// Draws `count` tabs of a list `height` px tall that scrolls, each 34 px tall with 2 px
    /// between, each telling where it was drawn. Returns the tabs and what they told.
    fn draw_list(count: usize, height: f32) -> (Vec<TabId>, TabRects) {
        let mut tabs = Tabs::default();
        let ids: Vec<TabId> = (0..count)
            .map(|index| tabs.open(format!("https://example.com/{index}")))
            .collect();
        let rects = TabRects::default();
        let mut app = TestAppContext::single();
        let (list_ids, list_rects) = (ids.clone(), rects.clone());
        let (_, cx) = app.add_window_view(move |_, _| {
            Harness(Box::new(move || {
                list_rects.begin_frame();
                div()
                    .id("list")
                    .w(px(250.))
                    .h(px(height))
                    .overflow_y_scroll()
                    .flex()
                    .flex_col()
                    .gap(px(2.))
                    .children(list_ids.iter().map(|id| {
                        div()
                            .relative()
                            .h(px(34.))
                            .flex_none()
                            .child(list_rects.tab(*id, Axis::Down))
                    }))
                    .into_any_element()
            }))
        });
        cx.run_until_parked();
        (ids, rects)
    }

    #[test]
    fn each_tab_tells_where_it_was_drawn() {
        let (ids, rects) = draw_list(3, 300.);
        let placed = rects.placed();
        assert_eq!(placed.iter().map(|tab| tab.id).collect::<Vec<_>>(), ids);
        for (index, tab) in placed.iter().enumerate() {
            let expected = Bounds::new(
                point(px(0.), px(36. * index as f32)),
                size(px(250.), px(34.)),
            );
            assert_eq!(tab.bounds, expected, "tab {index}");
            assert_eq!(tab.axis, Axis::Down);
        }
        // What was told is what a drop finds its place by.
        let at = |y: f32| maths::slot(&placed, &[], point(px(100.), px(y)));
        assert_eq!(at(10.), Some(DropAt::Before(ids[0])));
        assert_eq!(at(50.), Some(DropAt::Before(ids[1])));
        assert_eq!(at(60.), Some(DropAt::After(ids[1])));
    }

    #[test]
    fn a_tab_that_scrolled_out_of_its_list_is_not_told() {
        // Room for two and a half tabs: the fourth and later are under the edge of the list.
        let (ids, rects) = draw_list(6, 90.);
        let told: Vec<TabId> = rects.placed().iter().map(|tab| tab.id).collect();
        assert!(told.starts_with(&ids[..3]), "{told:?}");
        assert!(!told.contains(&ids[5]), "{told:?}");
        assert!(told.len() < ids.len());
    }

    #[test]
    fn a_list_scrolls_down_by_a_step_and_stops_at_its_ends() {
        let handle = ScrollHandle::new();
        let tracked = handle.clone();
        let mut app = TestAppContext::single();
        let (_, cx) = app.add_window_view(move |_, _| {
            Harness(Box::new(move || {
                div()
                    .id("list")
                    .w(px(250.))
                    .h(px(90.))
                    .overflow_y_scroll()
                    .track_scroll(&tracked)
                    .flex()
                    .flex_col()
                    .gap(px(2.))
                    .children((0..6).map(|_| div().h(px(34.)).flex_none()))
                    .into_any_element()
            }))
        });
        cx.run_until_parked();
        let furthest = f32::from(handle.max_offset().height);
        assert!(furthest > 0., "six rows do not fit 90 px");
        assert!(scroll_down_by(&handle, 20.));
        assert_eq!(f32::from(handle.offset().y), -20.);
        assert!(scroll_down_by(&handle, 10_000.));
        assert_eq!(f32::from(handle.offset().y), -furthest);
        assert!(!scroll_down_by(&handle, 5.), "at the end already");
        assert!(scroll_down_by(&handle, -10_000.));
        assert_eq!(f32::from(handle.offset().y), 0.);
        assert!(!scroll_down_by(&handle, -5.), "at the start already");
    }

    #[test]
    fn a_new_frame_forgets_the_last() {
        let (_, rects) = draw_list(3, 300.);
        assert_eq!(rects.placed().len(), 3);
        rects.begin_frame();
        assert!(rects.placed().is_empty());
        assert!(rects.strip.get().is_none());
        assert!(rects.listed.borrow().is_empty());
    }
}
