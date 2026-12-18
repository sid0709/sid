//! The links in an answer's words: a pointing hand over each, and a click on one opens it, in the browser (the view
//! says how: `Open`). A press that moves is a drag over the words, and opens nothing. Only a link to a web page or a
//! mail opens: an answer is written by a model, and a link of another kind (`javascript:`, `file:`) is drawn as a
//! link but goes nowhere.

use std::{cell::RefCell, ops::Range, rc::Rc};

use gpui::{
    AnyElement, App, Bounds, CursorStyle, DispatchPhase, HitboxBehavior, MouseButton,
    MouseDownEvent, MouseUpEvent, Pixels, Point, SharedString, TextLayout, Window, canvas,
    prelude::*, px, size,
};

/// What opens a link the person clicked: the view's own way to the browser.
pub type Open = Rc<dyn Fn(&str, &mut Window, &mut App)>;

/// How far a press may move and still be a click on a link.
const STILL: f32 = 4.0;

/// The link a press began on, and where.
type Press = Option<(String, Point<Pixels>)>;

/// The link a press began on: one for all the answers of a view.
#[derive(Clone, Default)]
pub struct Links(Rc<RefCell<Press>>);

/// Whether a link in an answer may be opened.
pub fn openable(address: &str) -> bool {
    let address = address.trim_start().to_ascii_lowercase();
    ["https://", "http://", "mailto:"]
        .iter()
        .any(|scheme| address.starts_with(scheme))
}

/// The boxes the letters of `range` were drawn in, one for each line they are on. A letter a line breaks after (a
/// space, a line break) has no box.
pub(crate) fn boxes(layout: &TextLayout, text: &str, range: Range<usize>) -> Vec<Bounds<Pixels>> {
    let height = layout.line_height();
    let mut out: Vec<Bounds<Pixels>> = Vec::new();
    let Some(letters) = text.get(range.clone()) else {
        return out;
    };
    for (offset, letter) in letters.char_indices() {
        let at = range.start + offset;
        let (Some(from), Some(to)) = (
            layout.position_for_index(at),
            layout.position_for_index(at + letter.len_utf8()),
        ) else {
            continue;
        };
        if to.y != from.y || to.x <= from.x {
            continue;
        }
        match out.last_mut() {
            Some(line) if line.origin.y == from.y => {
                line.size.width = (to.x - line.origin.x).max(line.size.width);
            }
            _ => out.push(Bounds::new(from, size(to.x - from.x, height))),
        }
    }
    out
}

impl Links {
    /// Over words laid out in `layout`: a pointing hand over each of `links` that can be opened, and a click on one
    /// opens it with `open`. It goes after the words in what holds them, so that their layout is done when it asks.
    pub fn over(
        &self,
        layout: TextLayout,
        text: SharedString,
        links: Vec<(Range<usize>, String)>,
        open: Open,
    ) -> AnyElement {
        let pressed = self.0.clone();
        canvas(
            move |_, window, _| {
                let mut hits = Vec::new();
                for (range, address) in links.iter().filter(|(_, address)| openable(address)) {
                    for bounds in boxes(&layout, &text, range.clone()) {
                        let hitbox = window.insert_hitbox(bounds, HitboxBehavior::Normal);
                        hits.push((hitbox, address.clone()));
                    }
                }
                hits
            },
            move |_, hits, window, _| {
                if hits.is_empty() {
                    return;
                }
                for (hitbox, _) in &hits {
                    window.set_cursor_style(CursorStyle::PointingHand, hitbox);
                }
                let hits = Rc::new(hits);
                window.on_mouse_event({
                    let (pressed, hits) = (pressed.clone(), hits.clone());
                    move |event: &MouseDownEvent, phase, window, _| {
                        if event.button != MouseButton::Left {
                            return;
                        }
                        // A press forgets the link one before it began on; one on a link remembers it.
                        if phase == DispatchPhase::Capture {
                            pressed.borrow_mut().take();
                        } else if let Some((_, address)) =
                            hits.iter().find(|(hitbox, _)| hitbox.is_hovered(window))
                        {
                            *pressed.borrow_mut() = Some((address.clone(), event.position));
                        }
                    }
                });
                window.on_mouse_event(move |event: &MouseUpEvent, phase, window, cx| {
                    if phase != DispatchPhase::Bubble || event.button != MouseButton::Left {
                        return;
                    }
                    let Some((address, at)) = pressed.borrow().clone() else {
                        return;
                    };
                    let on_it = hits
                        .iter()
                        .any(|(hitbox, link)| *link == address && hitbox.is_hovered(window));
                    let still = (event.position.x - at.x).abs() <= px(STILL)
                        && (event.position.y - at.y).abs() <= px(STILL);
                    if on_it && still {
                        pressed.borrow_mut().take();
                        open(&address, window, cx);
                    }
                });
            },
        )
        .absolute()
        .size_full()
        .into_any_element()
    }
}
