//! A part of a view drawn as a view of its own, so that GPUI can keep its last drawing while only another part of
//! the window moves (docs/ui-cpu.md, step 4).
//!
//! GPUI draws a view again with every view above it, but a view below it that is cached (`AnyView::cached`) and
//! was not notified is kept: its layout, hitboxes, listeners, key bindings, input handlers and deferred popups are
//! replayed from the frame before. A part is drawn by its owner's own code, with the owner's context, and is drawn
//! again each time the owner is notified, when its bounds change and on the window's refreshes (a hover). So it
//! shows nothing older than the owner's last change, and a frame that only moves something else keeps it.

use gpui::{
    AnyElement, AnyView, AppContext as _, Context, Empty, Entity, IntoElement, Render,
    StyleRefinement, Subscription, WeakEntity, Window,
};

/// How a part is drawn: by its owner, as part of the owner.
pub type Draw<V> = fn(&mut V, &mut Window, &mut Context<V>) -> AnyElement;

pub struct Part<V: 'static> {
    owner: WeakEntity<V>,
    draw: Draw<V>,
    _follows: Subscription,
}

impl<V: 'static> Part<V> {
    /// A part of the view `cx` is for, which `draw` draws. Make it when the owner is made, not while a frame is
    /// drawn, and let nothing read it before it is drawn in a frame: GPUI keeps a cached view in the window's care
    /// only when the view itself is first touched by its own drawing, and a part made or read earlier in the frame
    /// would no longer be drawn again when its owner changes.
    pub fn new(cx: &mut Context<V>, draw: Draw<V>) -> Entity<Self> {
        let owner = cx.entity();
        cx.new(|cx| Self {
            owner: owner.downgrade(),
            draw,
            _follows: cx.observe(&owner, |_, _, cx| cx.notify()),
        })
    }

    /// The part as an element of its owner's tree, laid out with `style` (the part's size cannot follow from what
    /// it shows: it is laid out before it is drawn), and kept from the frame before when nothing it shows changed.
    pub fn view(part: &Entity<Self>, style: StyleRefinement) -> AnyView {
        AnyView::from(part.clone()).cached(style)
    }
}

impl<V: 'static> Render for Part<V> {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let draw = self.draw;
        self.owner
            .update(cx, |owner, cx| draw(owner, window, cx))
            .unwrap_or_else(|_| Empty.into_any_element())
    }
}

#[cfg(test)]
mod tests {
    use std::{cell::Cell, rc::Rc, time::Duration};

    use gpui::{Styled as _, TestAppContext, div, prelude::*, svg};

    use super::*;
    use crate::frame::{STEP, turning};

    /// A window with a part that shows a word, and a ring that turns beside it in a view of its own.
    struct Owner {
        word: &'static str,
        part_drawn: Rc<Cell<usize>>,
        part: Option<Entity<Part<Owner>>>,
        ring: Option<Entity<Ring>>,
    }

    struct Ring {
        drawn: Rc<Cell<usize>>,
    }

    impl Render for Ring {
        fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
            self.drawn.set(self.drawn.get() + 1);
            turning(svg().path("spinner").size_4(), Duration::from_millis(900))
        }
    }

    impl Render for Owner {
        fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
            div()
                .size_full()
                .children(
                    self.part
                        .as_ref()
                        .map(|part| Part::view(part, StyleRefinement::default().size_full())),
                )
                .children(self.ring.clone())
        }
    }

    #[gpui::test]
    fn a_part_is_kept_while_something_else_moves_and_drawn_again_when_its_owner_changes(
        cx: &mut TestAppContext,
    ) {
        let part_drawn = Rc::new(Cell::new(0));
        let ring_drawn = Rc::new(Cell::new(0));
        let (owner, cx) = cx.add_window_view(|_, cx| {
            let part = Part::new(cx, |owner: &mut Owner, _, _| {
                owner.part_drawn.set(owner.part_drawn.get() + 1);
                div().size_full().child(owner.word).into_any_element()
            });
            Owner {
                word: "first",
                part_drawn: part_drawn.clone(),
                part: Some(part),
                ring: Some(cx.new(|_| Ring {
                    drawn: ring_drawn.clone(),
                })),
            }
        });
        cx.run_until_parked();
        let (part_first, ring_first) = (part_drawn.get(), ring_drawn.get());
        assert!(part_first >= 1 && ring_first >= 1);
        // The ring turns five steps: it is drawn each step, the part is kept.
        for _ in 0..5 {
            cx.executor().advance_clock(STEP);
            cx.run_until_parked();
        }
        assert_eq!(ring_drawn.get(), ring_first + 5);
        assert_eq!(part_drawn.get(), part_first, "the part was kept");
        // The owner changes: the part is drawn again, and shows the change.
        owner.update(cx, |owner, cx| {
            owner.word = "second";
            cx.notify();
        });
        cx.run_until_parked();
        assert_eq!(part_drawn.get(), part_first + 1);
    }
}
