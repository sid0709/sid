use std::{cell::Cell, rc::Rc, time::Duration};

use agent_home::{frame::STEP, part::Part};
use gpui::{
    AnyElement, Context, Entity, IntoElement, Render, StyleRefinement, TestAppContext, Window, div,
    prelude::*, px,
};

use super::{Motion, Rings, in_layer, turning};

/// A window like a browser window: a cached view with a loading tab's ring in it and one in a deferred flyout,
/// and the motion layer over it.
struct Shell {
    rings: Rings,
    drawn: Rc<Cell<usize>>,
    loading: bool,
    view: Entity<Part<Shell>>,
    motion: Entity<Motion>,
}

fn draw(shell: &mut Shell, _: &mut Window, _: &mut Context<Shell>) -> AnyElement {
    shell.drawn.set(shell.drawn.get() + 1);
    let loading = shell.loading;
    shell.rings.clone().drawing(|| {
        let ring = || turning("spinner", 16., 0x3d6cf5, Duration::from_millis(900));
        div()
            .size_full()
            .child(
                div()
                    .w(px(100.))
                    .h(px(30.))
                    .when(loading, |tab| tab.child(ring())),
            )
            .when(loading, |view| {
                view.child(
                    gpui::deferred(in_layer(1, || div().size(px(40.)).child(ring())))
                        .with_priority(1),
                )
            })
            .into_any_element()
    })
}

impl Render for Shell {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        div()
            .relative()
            .size_full()
            .child(Part::view(
                &self.view,
                StyleRefinement::default().size_full(),
            ))
            .child(self.motion.clone())
    }
}

#[gpui::test]
fn the_rings_turn_over_the_kept_view_and_leave_with_the_load(cx: &mut TestAppContext) {
    let drawn = Rc::new(Cell::new(0));
    let (shell, cx) = cx.add_window_view(|_, cx| {
        let rings = Rings::default();
        Shell {
            view: Part::new(cx, draw),
            motion: cx.new(|_| Motion::new(rings.clone())),
            rings,
            drawn: drawn.clone(),
            loading: true,
        }
    });
    cx.run_until_parked();
    let rings = shell.read_with(cx, |shell, _| shell.rings.clone());
    let places = rings.places();
    assert_eq!(places.len(), 2);
    assert_eq!(places[0].layer, 0);
    assert_eq!(
        places[1].layer, 1,
        "the flyout's ring is drawn over the flyout"
    );
    assert_eq!(places[0].bounds.size.width, px(16.));
    let first = drawn.get();
    // Five steps of the rings: the view is kept, and its places with it.
    for _ in 0..5 {
        cx.executor().advance_clock(STEP);
        cx.run_until_parked();
    }
    assert_eq!(
        drawn.get(),
        first,
        "the view was kept while its rings turned"
    );
    assert_eq!(rings.places(), places);
    // The page has loaded: the view is drawn again, without its rings, and nothing more turns.
    shell.update(cx, |shell, cx| {
        shell.loading = false;
        cx.notify();
    });
    cx.run_until_parked();
    assert_eq!(drawn.get(), first + 1);
    assert!(rings.places().is_empty());
    for _ in 0..3 {
        cx.executor().advance_clock(STEP);
        cx.run_until_parked();
    }
    assert_eq!(drawn.get(), first + 1);
}

#[test]
fn a_ring_drawn_outside_a_kept_view_turns_by_itself() {
    let rings = Rings::default();
    let _ = turning("spinner", 16., 0, Duration::from_millis(900));
    assert!(rings.places().is_empty());
    // Inside, nothing is placed until the element is laid out.
    rings.drawing(|| turning("spinner", 16., 0, Duration::from_millis(900)));
    assert!(rings.places().is_empty());
}
