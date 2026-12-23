//! A picture of a chat, large, over all of the window: the wheel makes it larger and smaller about the pointer, a drag
//! moves what is in view, and a press beside it, Escape or its button closes it. Both desktop views open it.

mod frame;
#[cfg(test)]
mod tests;

use std::{cell::Cell, rc::Rc, sync::Arc};

use design_tokens::radius;
use gpui::{
    AppContext as _, Bounds, Context, CursorStyle, Div, EventEmitter, FocusHandle, FontWeight,
    KeyDownEvent, MouseButton, MouseDownEvent, MouseMoveEvent, MouseUpEvent, ObjectFit, Pixels,
    Point, Render, RenderImage, Rgba, ScrollWheelEvent, SharedString, Stateful, Window, canvas,
    div, img, prelude::*, px, rgb, rgba,
};
use sid_harness::work::Handed;

use crate::{assets::sf_icon_w, files, named::Named as _};
use frame::Frame;

const BAR: Pixels = px(52.);
const BUTTON: Pixels = px(32.);
/// The room the window's own buttons have at the left of the bar.
const WINDOW_BUTTONS: Pixels = if cfg!(target_os = "macos") {
    px(88.)
} else {
    px(20.)
};
/// How far the wheel turns for the picture to be 2.7 times as large, and the most one turn counts for.
const WHEEL: f32 = 240.;
const TURN: f32 = 120.;
/// What a press on a button of the bar, or on a key, does to its size.
const STEP: f32 = 1.5;
/// How far a press may slip and still be a press.
const SLIP: f32 = 4.;

/// What is behind the picture. It is dark in both themes, as a picture is best seen.
const BEHIND: u32 = 0x1012_15f2;
/// About how that looks over the window, for what the system draws on it.
pub const GROUND: u32 = 0x1a1c1f;
const INK: u32 = 0xf4f5f7;

/// What the window is to do.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Asked {
    Close,
    OpenInTab,
}

/// What its buttons say, in the person's language.
#[derive(Clone)]
pub struct Words {
    pub larger: SharedString,
    pub smaller: SharedString,
    pub whole: SharedString,
    pub open: SharedString,
    pub close: SharedString,
    pub broken: SharedString,
}

enum Picture {
    Read,
    Broken,
    /// The picture, and then each time half as large: one much larger than it is shown is drawn from the size nearest it.
    Ready(Vec<Arc<RenderImage>>),
}

struct Press {
    from: Point<Pixels>,
    last: Point<Pixels>,
    slipped: bool,
    beside: bool,
}

pub struct PictureView {
    name: SharedString,
    is_file: bool,
    words: Words,
    picture: Picture,
    frame: Frame,
    /// Where the last frame drew the stage.
    stage: Rc<Cell<Option<Bounds<Pixels>>>>,
    press: Option<Press>,
    focus: FocusHandle,
    /// What of the window's top is not seen, and what the system's buttons take of the bar's right end.
    kept: (f32, f32),
}

impl EventEmitter<Asked> for PictureView {}

impl PictureView {
    pub fn new(picture: Handed, name: String, words: Words, cx: &mut Context<Self>) -> Self {
        let is_file = matches!(picture, Handed::File(_));
        let read = cx.background_spawn(async move { files::sizes(&picture) });
        cx.spawn(async move |view, cx| {
            let sizes = read.await;
            let _ = view.update(cx, |view, cx| {
                view.picture = match sizes {
                    Some((sizes, size)) => {
                        view.frame = Frame::new(size);
                        Picture::Ready(sizes)
                    }
                    None => Picture::Broken,
                };
                cx.notify();
            });
        })
        .detach();
        Self {
            name: name.into(),
            is_file,
            words,
            picture: Picture::Read,
            frame: Frame::new((1., 1.)),
            stage: Rc::default(),
            press: None,
            focus: cx.focus_handle(),
            kept: (0., 0.),
        }
    }

    pub fn focus(&self) -> &FocusHandle {
        &self.focus
    }

    /// Keeps `top` of the window clear, and `right` of the bar: what is above the screen, and the system's own buttons, where
    /// they stand on what the app draws (Windows).
    pub fn keep_clear(&mut self, top: f32, right: f32) {
        self.kept = (top, right);
    }

    /// Lets go of what the window keeps to draw it, as it closes.
    pub fn let_go(&mut self, window: &mut Window) {
        if let Picture::Ready(sizes) = std::mem::replace(&mut self.picture, Picture::Read) {
            for picture in sizes {
                let _ = window.drop_image(picture);
            }
        }
    }

    fn is_ready(&self) -> bool {
        matches!(self.picture, Picture::Ready(_))
    }

    fn enlarge(&mut self, times: f32, about: Option<Point<Pixels>>, cx: &mut Context<Self>) {
        if self.is_ready() {
            self.frame.enlarge(times, about.map(place));
            cx.notify();
        }
    }

    fn turned(&mut self, event: &ScrollWheelEvent, _: &mut Window, cx: &mut Context<Self>) {
        cx.stop_propagation();
        let up = f32::from(event.delta.pixel_delta(px(30.)).y).clamp(-TURN, TURN);
        if up != 0. {
            self.enlarge((up / WHEEL).exp(), Some(event.position), cx);
        }
    }

    fn pressed(&mut self, event: &MouseDownEvent, window: &mut Window, cx: &mut Context<Self>) {
        cx.stop_propagation();
        window.focus(&self.focus);
        let beside = !self.is_ready() || !self.frame.holds(place(event.position));
        if event.click_count == 2 && !beside {
            self.press = None;
            if self.frame.is_whole() {
                // To its own size, or twice what fits when that is no more.
                let own = 1. / self.frame.zoom();
                self.enlarge(own.max(2.), Some(event.position), cx);
            } else {
                self.frame.show_whole();
                cx.notify();
            }
            return;
        }
        self.press = Some(Press {
            from: event.position,
            last: event.position,
            slipped: false,
            beside,
        });
        cx.notify();
    }

    fn dragged(&mut self, event: &MouseMoveEvent, cx: &mut Context<Self>) {
        let Some(press) = &mut self.press else {
            return;
        };
        if event.pressed_button != Some(MouseButton::Left) {
            self.press = None;
            cx.notify();
            return;
        }
        let from = event.position - press.from;
        press.slipped |= f32::from(from.x).hypot(f32::from(from.y)) > SLIP;
        if press.slipped {
            let by = place(event.position - press.last);
            press.last = event.position;
            self.frame.push(by);
            cx.notify();
        }
    }

    fn released(&mut self, cx: &mut Context<Self>) {
        let Some(press) = self.press.take() else {
            return;
        };
        if press.beside && !press.slipped {
            cx.emit(Asked::Close);
        }
        cx.notify();
    }

    fn typed(&mut self, event: &KeyDownEvent, _: &mut Window, cx: &mut Context<Self>) {
        // Nothing typed here is for what is under it.
        cx.stop_propagation();
        let key = &event.keystroke;
        match key.key.as_str() {
            "escape" | "space" | "enter" => cx.emit(Asked::Close),
            "w" if key.modifiers.platform || key.modifiers.control => cx.emit(Asked::Close),
            "=" | "+" => self.enlarge(STEP, None, cx),
            "-" | "_" => self.enlarge(1. / STEP, None, cx),
            "0" => {
                self.frame.show_whole();
                cx.notify();
            }
            _ => {}
        }
    }

    fn bar(&self, cx: &Context<Self>) -> Div {
        let ready = self.is_ready();
        let percent = format!("{:.0}%", self.frame.zoom() * 100.);
        div()
            .flex_none()
            .h(BAR)
            .pl(WINDOW_BUTTONS)
            .pr(px(14. + self.kept.1))
            .flex()
            .items_center()
            .gap(px(4.))
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .truncate()
                    .text_size(px(14.))
                    .line_height(px(20.))
                    .font_weight(FontWeight::MEDIUM)
                    .child(self.name.clone()),
            )
            .when(ready, |bar| {
                bar.child(
                    button("picture-smaller", Some("minus"), &self.words.smaller)
                        .on_click(cx.listener(|view, _, _, cx| view.enlarge(1. / STEP, None, cx))),
                )
                .child(
                    button("picture-whole", None, &self.words.whole)
                        .w(px(56.))
                        .text_size(px(13.))
                        .child(percent)
                        .on_click(cx.listener(|view, _, _, cx| {
                            view.frame.show_whole();
                            cx.notify();
                        })),
                )
                .child(
                    button("picture-larger", Some("plus"), &self.words.larger)
                        .on_click(cx.listener(|view, _, _, cx| view.enlarge(STEP, None, cx))),
                )
            })
            .when(self.is_file, |bar| {
                bar.child(
                    button("picture-open", Some("arrow"), &self.words.open)
                        .on_click(cx.listener(|_, _, _, cx| cx.emit(Asked::OpenInTab))),
                )
            })
            .child(
                button("picture-close", Some("x"), &self.words.close)
                    .on_click(cx.listener(|_, _, _, cx| cx.emit(Asked::Close))),
            )
    }
}

fn place(at: Point<Pixels>) -> (f32, f32) {
    (at.x.into(), at.y.into())
}

fn button(id: &'static str, glyph: Option<&'static str>, says: &SharedString) -> Stateful<Div> {
    let ink: Rgba = rgb(INK);
    let theme = crate::theme::SfTheme::new(true, design_tokens::Tokens::of(true).card);
    div()
        .id(id)
        .named(move || id.into())
        .flex_none()
        .size(BUTTON)
        .flex()
        .items_center()
        .justify_center()
        .rounded(radius::button(f32::from(BUTTON)))
        .cursor_pointer()
        .hover(|style| style.bg(rgba(0xffff_ff24)))
        .children(glyph.map(|glyph| sf_icon_w(glyph, 16., "1.8", ink)))
        .tooltip(crate::view::hint(says.to_string(), theme))
}

impl Render for PictureView {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let size = window.viewport_size();
        let stage = self.stage.get().map_or(
            (
                0.,
                f32::from(BAR),
                size.width.into(),
                f32::from(size.height - BAR),
            ),
            |at| {
                let (left, top) = place(at.origin);
                (left, top, at.size.width.into(), at.size.height.into())
            },
        );
        self.frame.stand_in(stage);
        let (left, top, width, height) = self.frame.shown();
        let drawn = match &self.picture {
            Picture::Ready(sizes) => {
                let wanted = width * window.scale_factor();
                let sharp = |picture: &&Arc<RenderImage>| picture.size(0).width.0 as f32 >= wanted;
                sizes.iter().rev().find(sharp).or(sizes.first()).cloned()
            }
            _ => None,
        };
        let cursor = match &self.press {
            Some(_) if self.frame.moves() => CursorStyle::ClosedHand,
            _ if self.is_ready() && self.frame.moves() => CursorStyle::OpenHand,
            _ => CursorStyle::Arrow,
        };
        let (seen, us, before) = (self.stage.clone(), cx.entity_id(), self.stage.get());
        div()
            .id("picture-view")
            .size_full()
            .occlude()
            .track_focus(&self.focus)
            .on_key_down(cx.listener(Self::typed))
            .flex()
            .flex_col()
            .pt(px(self.kept.0))
            .bg(rgba(BEHIND))
            .text_color(rgb(INK))
            .font_family(design_tokens::text::FAMILY)
            .child(self.bar(cx))
            .child(
                div()
                    .id("picture-stage")
                    .named(|| "picture-stage".into())
                    .relative()
                    .flex_1()
                    .min_h_0()
                    .overflow_hidden()
                    .cursor(cursor)
                    .on_scroll_wheel(cx.listener(Self::turned))
                    .on_mouse_down(MouseButton::Left, cx.listener(Self::pressed))
                    .on_mouse_up(
                        MouseButton::Left,
                        cx.listener(|view, _: &MouseUpEvent, _, cx| view.released(cx)),
                    )
                    .on_mouse_up_out(
                        MouseButton::Left,
                        cx.listener(|view, _: &MouseUpEvent, _, cx| {
                            view.press = None;
                            cx.notify();
                        }),
                    )
                    .child({
                        let view = cx.weak_entity();
                        canvas(
                            move |bounds, _, cx| {
                                seen.set(Some(bounds));
                                // The window has another size: what is shown follows it.
                                if before != Some(bounds) {
                                    cx.defer(move |cx| cx.notify(us));
                                }
                            },
                            // A drag goes on past the stage's edges.
                            move |_, _, window, _| {
                                window.on_mouse_event(
                                    move |event: &MouseMoveEvent, phase, _, cx| {
                                        if phase == gpui::DispatchPhase::Capture {
                                            let _ =
                                                view.update(cx, |view, cx| view.dragged(event, cx));
                                        }
                                    },
                                );
                            },
                        )
                        .absolute()
                        .size_full()
                    })
                    .children(drawn.map(|picture| {
                        div()
                            .named(|| "picture".into())
                            .absolute()
                            .left(px(left))
                            .top(px(top))
                            .w(px(width))
                            .h(px(height))
                            // What a picture leaves clear is paper, as in the page it is from.
                            .bg(rgb(0xffffff))
                            .child(img(picture).size_full().object_fit(ObjectFit::Fill))
                    }))
                    .when(matches!(self.picture, Picture::Broken), |stage| {
                        stage.child(
                            div()
                                .size_full()
                                .flex()
                                .items_center()
                                .justify_center()
                                .text_size(px(14.))
                                .child(self.words.broken.clone()),
                        )
                    }),
            )
    }
}
