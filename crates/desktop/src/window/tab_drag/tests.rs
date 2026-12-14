use browser_core::Tabs;
use gpui::{
    AnyElement, Bounds, Context, Render, TestAppContext, Window, div, point, prelude::*, px, size,
};

use super::*;

/// A view that draws what a test gives it: a list that scrolls needs a view to be drawn in.
pub(super) struct Harness(Box<dyn Fn() -> AnyElement>);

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

#[test]
fn a_tab_over_an_edge_of_the_page_splits_it_and_the_middle_does_not() {
    use super::maths::{SPLIT_EDGE, SplitSide, split_side_within};
    let split_side = |page, pointer| split_side_within(page, pointer, SPLIT_EDGE);
    // A page 1000 wide from x 200, 700 tall from y 100.
    let page = (200., 100., 1000., 700.);
    assert_eq!(
        split_side(page, point(px(250.), px(400.))),
        Some(SplitSide::Left)
    );
    assert_eq!(
        split_side(page, point(px(499.), px(400.))),
        Some(SplitSide::Left)
    );
    assert_eq!(split_side(page, point(px(700.), px(400.))), None);
    assert_eq!(
        split_side(page, point(px(901.), px(400.))),
        Some(SplitSide::Right)
    );
    assert_eq!(
        split_side(page, point(px(1190.), px(790.))),
        Some(SplitSide::Right)
    );
    // Off the page: above it (the toolbar), beside it (the sidebar), below it.
    assert_eq!(split_side(page, point(px(250.), px(60.))), None);
    assert_eq!(split_side(page, point(px(150.), px(400.))), None);
    assert_eq!(split_side(page, point(px(250.), px(850.))), None);
    // A narrow page is not split by a drop.
    assert_eq!(
        split_side((0., 0., 300., 700.), point(px(10.), px(400.))),
        None
    );
}

/// Tabs carried out of the middle of a strip go back before the first tab after them that stayed;
/// out of its end, after the last one before them; and a strip they were all of has no place.
#[test]
fn carried_tabs_go_back_beside_the_tabs_that_stayed() {
    let mut tabs = Tabs::default();
    let [a, b, c, d] =
        std::array::from_fn(|index| tabs.open(format!("https://example.com/{index}")));
    let order = [a, b, c, d];
    assert_eq!(carry::place_of(&order, &[b]), Some(DropAt::Before(c)));
    assert_eq!(carry::place_of(&order, &[b, c]), Some(DropAt::Before(d)));
    assert_eq!(carry::place_of(&order, &[a, c]), Some(DropAt::Before(d)));
    assert_eq!(carry::place_of(&order, &[c, d]), Some(DropAt::After(b)));
    assert_eq!(carry::place_of(&order, &[a, b, c, d]), None);
    assert_eq!(carry::place_of(&order, &[]), None);
}

/// A tab carried in a window of its own splits the page only near its edges, so the window can
/// go over most of the page.
#[test]
fn a_carried_tab_splits_the_page_only_at_its_very_edges() {
    use super::maths::{CARRIED_SPLIT_EDGE, SplitSide, split_side_within};
    // A page 1000 wide from x 200, 700 tall from y 100: 120 px at each side.
    let page = (200., 100., 1000., 700.);
    let at = |x: f32| split_side_within(page, point(px(x), px(400.)), CARRIED_SPLIT_EDGE);
    assert_eq!(at(310.), Some(SplitSide::Left));
    assert_eq!(at(330.), None);
    assert_eq!(at(499.), None);
    assert_eq!(at(1070.), None);
    assert_eq!(at(1090.), Some(SplitSide::Right));
}
