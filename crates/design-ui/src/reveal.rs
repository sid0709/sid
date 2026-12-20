//! What a search led to, brought into view: a part that scrolls the page it is in until it shows.

use design_tokens::reveal;
use gpui::{AnyElement, App, ElementId, ScrollHandle, Window, canvas, div, point, prelude::*};

/// A part, wrapped to scroll the scroller `handle` follows until the part is in view with some
/// room round it. It looks a few times, since the page is not always laid out the first time it is
/// drawn, and then leaves the page to be scrolled by hand; `id` names what was looked for, so that
/// looking for something else starts over.
#[derive(IntoElement)]
pub struct Reveal {
    id: ElementId,
    handle: ScrollHandle,
    part: AnyElement,
}

impl Reveal {
    pub fn new(id: impl Into<ElementId>, handle: &ScrollHandle, part: impl IntoElement) -> Self {
        Self {
            id: id.into(),
            handle: handle.clone(),
            part: part.into_any_element(),
        }
    }
}

impl RenderOnce for Reveal {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let looks = window.use_keyed_state(self.id, cx, |_, _| 0_u8);
        let looking = *looks.read(cx) < reveal::LOOKS;
        let handle = self.handle;
        div().relative().child(self.part).when(looking, |wrap| {
            wrap.child(
                canvas(
                    move |bounds, window, cx| {
                        let view = handle.bounds();
                        if view.size.height <= gpui::px(0.) {
                            // Not laid out yet: look again next frame.
                            window.refresh();
                            return;
                        }
                        let top = bounds.top() - reveal::ROOM;
                        let bottom = bounds.bottom() + reveal::ROOM;
                        let shift = if top < view.top() {
                            view.top() - top
                        } else if bottom > view.bottom() {
                            // A part taller than the page shows its top.
                            (view.bottom() - bottom).max(view.top() - top)
                        } else {
                            looks.update(cx, |looked, _| *looked = reveal::LOOKS);
                            return;
                        };
                        looks.update(cx, |looked, _| *looked += 1);
                        let mut offset = handle.offset();
                        offset.y =
                            (offset.y + shift).clamp(-handle.max_offset().height, gpui::px(0.));
                        handle.set_offset(point(offset.x, offset.y));
                        window.refresh();
                    },
                    |_, _, _, _| {},
                )
                .absolute()
                .size_full(),
            )
        })
    }
}
