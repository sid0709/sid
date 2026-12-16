//! The rings that turn in a browser window (a loading tab, the proxy check, an extension panel that opens), drawn
//! over the window's cached browser view (docs/ui-cpu.md, step 4). While the view is drawn, a ring leaves only its
//! place. The motion layer over the view draws the rings at those places, clipped as the places were, a step every
//! `frame::STEP`. A step draws only the layer and the window's thin root; the view is kept from the frame before.

use std::{cell::RefCell, collections::BTreeMap, rc::Rc, time::Duration};

use agent_home::frame;
use gpui::{
    AnyElement, Bounds, Context, IntoElement, Pixels, Render, Transformation, Window, canvas, div,
    percentage, prelude::*, px,
};

use crate::icons::icon;

/// Where a ring is drawn, and what it is.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Place {
    pub(crate) name: &'static str,
    pub(crate) size: f32,
    pub(crate) color: u32,
    pub(crate) period: Duration,
    pub(crate) bounds: Bounds<Pixels>,
    /// What of the window the place's drawing showed: a ring scrolled out of its list is cut as its place was.
    pub(crate) clip: Bounds<Pixels>,
    /// The deferred layer the place was in (`gpui::deferred`'s priority), 0 for the window's own.
    pub(crate) layer: usize,
}

/// The places of the rings of the view's last drawing. Clones share them: the view puts them, the layer reads them.
#[derive(Clone, Default)]
pub(crate) struct Rings(Rc<RefCell<Vec<Place>>>);

thread_local! {
    /// The rings of the view being drawn now, and the deferred layer being made (0: the window's own).
    static DRAWING: RefCell<Option<(Rings, usize)>> = const { RefCell::new(None) };
}

impl Rings {
    /// Makes the view's elements with `draw`, its rings put in places here. The places of its last drawing go.
    pub(crate) fn drawing<R>(&self, draw: impl FnOnce() -> R) -> R {
        self.0.borrow_mut().clear();
        let before = DRAWING.with(|drawing| drawing.replace(Some((self.clone(), 0))));
        let made = draw();
        DRAWING.with(|drawing| *drawing.borrow_mut() = before);
        made
    }

    pub(crate) fn places(&self) -> Vec<Place> {
        self.0.borrow().clone()
    }
}

/// Makes what `make` makes for the deferred layer drawn at `priority`: its rings are drawn over that layer.
pub(crate) fn in_layer<R>(priority: usize, make: impl FnOnce() -> R) -> R {
    let set = |layer: usize| {
        DRAWING.with(|drawing| {
            let mut drawing = drawing.borrow_mut();
            drawing
                .as_mut()
                .map(|(_, now)| std::mem::replace(now, layer))
        })
    };
    let before = set(priority);
    let made = make();
    if let Some(before) = before {
        set(before);
    }
    made
}

/// The icon `name`, turning once in `period`. While a browser view is drawn it is a place the motion layer draws
/// it at; anywhere else it turns by itself (`agent_home::frame::turning`).
pub(crate) fn turning(name: &'static str, size: f32, color: u32, period: Duration) -> AnyElement {
    let Some((rings, layer)) = DRAWING.with(|drawing| drawing.borrow().clone()) else {
        return frame::turning(icon(name, size, color), period).into_any_element();
    };
    let place = canvas(
        move |bounds, window, _| {
            rings.0.borrow_mut().push(Place {
                name,
                size,
                color,
                period,
                bounds,
                clip: window.content_mask().bounds,
                layer,
            });
        },
        |_, _, _, _| {},
    )
    .size_full();
    div()
        .size(px(size))
        .flex_none()
        .child(place)
        .into_any_element()
}

/// The layer over a browser view that draws its rings.
pub(crate) struct Motion {
    rings: Rings,
}

impl Motion {
    pub(crate) fn new(rings: Rings) -> Self {
        Self { rings }
    }
}

impl Render for Motion {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        let places = self.rings.places();
        let at = frame::stepped(frame::STEP);
        let mut layers: BTreeMap<usize, Vec<AnyElement>> = BTreeMap::new();
        for place in &places {
            layers.entry(place.layer).or_default().push(ring(place, at));
        }
        let mut over = div().absolute().top_0().left_0().size_full();
        if !places.is_empty() {
            over = over.child(frame::redraw_after(frame::STEP));
        }
        for (layer, rings) in layers {
            let group = div()
                .absolute()
                .top_0()
                .left_0()
                .size_full()
                .children(rings);
            over = if layer == 0 {
                over.child(group)
            } else {
                over.child(gpui::deferred(group).with_priority(layer))
            };
        }
        over
    }
}

/// A ring at its place, `at` on the clock of what turns.
fn ring(place: &Place, at: Duration) -> AnyElement {
    let (clip, bounds) = (place.clip, place.bounds);
    let round = frame::turned(at, place.period);
    div()
        .absolute()
        .left(clip.origin.x)
        .top(clip.origin.y)
        .w(clip.size.width)
        .h(clip.size.height)
        .overflow_hidden()
        .child(
            div()
                .absolute()
                .left(bounds.origin.x - clip.origin.x)
                .top(bounds.origin.y - clip.origin.y)
                .child(
                    icon(place.name, place.size, place.color)
                        .with_transformation(Transformation::rotate(percentage(round))),
                ),
        )
        .into_any_element()
}

#[cfg(test)]
mod tests;
