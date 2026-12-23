//! The sloth's window: the frame of the clip playing, 12 times a second, and what a press, a drag or a right press
//! (its menu) does.

use std::{
    collections::HashMap,
    sync::Arc,
    time::{Duration, Instant},
};

use gpui::{
    Context, ImageSource, MouseButton, MouseDownEvent, MouseMoveEvent, Pixels, Point, Render,
    RenderImage, Task, Timer, Window, WindowHandle, div, img, prelude::*,
};
use hutchpet::{Character, Clip, Director, FPS, Want, frame_at};

use super::place::Drag;
use crate::window::BrowserWindow;

/// Clips kept decoded at once: the one playing, the one before it and the reaction between them.
const KEPT: usize = 3;
/// How far the pointer goes with the button down before a press becomes a drag.
const DRAG_START: f32 = 3.;
/// How often a dragged window catches up with the pointer.
const FOLLOW_EVERY: Duration = Duration::from_millis(8);

/// A clip's frames, each ready to draw.
type Decoded = Arc<Vec<Arc<RenderImage>>>;

/// A press of the main button, until it ends (a press) or the pointer moves away with it (a drag).
struct Press {
    at: Point<Pixels>,
    drag: Option<Drag>,
}

pub(crate) struct PetView {
    character: Character,
    director: Director,
    born: Instant,
    want: Want,
    /// The browser window a press brings forward.
    target: Option<WindowHandle<BrowserWindow>>,
    decoded: HashMap<Clip, Decoded>,
    /// The decoded clips, the one used last at the end.
    used: Vec<Clip>,
    decoding: Option<Task<()>>,
    /// The frame on screen.
    shown: Option<Arc<RenderImage>>,
    press: Option<Press>,
    _ticks: Task<()>,
}

impl PetView {
    pub(super) fn new(character: Character, window: &mut Window, cx: &mut Context<Self>) -> Self {
        let ticks = cx.spawn_in(window, async move |view, cx| {
            loop {
                Timer::after(Duration::from_millis(1000 / FPS)).await;
                if view
                    .update_in(cx, |view, window, cx| view.tick(window, cx))
                    .is_err()
                {
                    break;
                }
            }
        });
        let mut view = Self {
            character,
            director: Director::new(Want::Idle, 0),
            born: Instant::now(),
            want: Want::Idle,
            target: None,
            decoded: HashMap::new(),
            used: Vec::new(),
            decoding: None,
            shown: None,
            press: None,
            _ticks: ticks,
        };
        view.tick(window, cx);
        view
    }

    /// Who plays the sloth, what the agent calls for now, and the window a press brings forward.
    pub(super) fn set_reading(
        &mut self,
        character: Character,
        want: Want,
        target: Option<WindowHandle<BrowserWindow>>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if character != self.character {
            // The other character's frames leave the window's memory; the next tick decodes the new one's clip.
            self.decoding = None;
            self.shown = None;
            for (_, frames) in self.decoded.drain() {
                for frame in frames.iter() {
                    window.drop_image(frame.clone()).ok();
                }
            }
            self.used.clear();
            self.character = character;
            cx.notify();
        }
        self.want = want;
        self.target = target;
    }

    fn now_ms(&self) -> u64 {
        self.born.elapsed().as_millis() as u64
    }

    /// Moves to the frame of this moment, decoding the clip first when it is not yet.
    fn tick(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let now = self.now_ms();
        let playing = self.director.update(self.want, now);
        let Some(frames) = self.decoded.get(&playing.clip).cloned() else {
            self.decode(playing.clip, window, cx);
            return;
        };
        self.mark_used(playing.clip, window);
        let frame =
            frames[frame_at(playing.clip, playing.start_ms, now).min(frames.len() - 1)].clone();
        if self
            .shown
            .as_ref()
            .is_none_or(|shown| !Arc::ptr_eq(shown, &frame))
        {
            self.shown = Some(frame);
            cx.notify();
        }
    }

    /// Decodes a clip away from the window, one at a time; the frame on screen stays until it is ready.
    fn decode(&mut self, clip: Clip, window: &mut Window, cx: &mut Context<Self>) {
        if self.decoding.is_some() {
            return;
        }
        let bytes = clip.bytes(self.character);
        self.decoding = Some(cx.spawn_in(window, async move |view, cx| {
            let frames = cx.background_spawn(async move { pictures(bytes) }).await;
            view.update_in(cx, |view, window, cx| {
                view.decoding = None;
                if let Some(frames) = frames {
                    view.decoded.insert(clip, Arc::new(frames));
                    view.tick(window, cx);
                }
            })
            .ok();
        }));
    }

    /// Puts `clip` last among the decoded, and lets go of the clip used longest ago when too many are kept (its
    /// frames leave the window's memory as well).
    fn mark_used(&mut self, clip: Clip, window: &mut Window) {
        self.used.retain(|used| *used != clip);
        self.used.push(clip);
        while self.used.len() > KEPT {
            let old = self.used.remove(0);
            if let Some(frames) = self.decoded.remove(&old) {
                for frame in frames.iter() {
                    window.drop_image(frame.clone()).ok();
                }
            }
        }
    }

    /// Brings Sid forward with the agent's panel open in the window the agent is about.
    fn open_agent(&self, cx: &mut Context<Self>) {
        let Some(target) = self.target else {
            return;
        };
        target.update(cx, super::open_agent).ok();
    }

    /// A dance, from now.
    pub(super) fn dance(&mut self, cx: &mut Context<Self>) {
        let now = self.now_ms();
        self.director.dance(now);
        cx.notify();
    }

    /// The sloth's menu at `position`, drawn by the system; a dance where there is none.
    fn open_menu(&mut self, position: Point<Pixels>, window: &mut Window, cx: &mut Context<Self>) {
        self.press = None;
        #[cfg(any(target_os = "macos", target_os = "windows"))]
        if let Some(target) = self.target
            && crate::chrome::popup::native::show_pet_menu(target, position, window, cx)
        {
            return;
        }
        let _ = (position, window);
        self.dance(cx);
    }
}

/// Moves the window with the pointer until the main button is up.
fn follow(drag: Drag, window: &mut Window, cx: &mut Context<PetView>) {
    cx.spawn_in(window, async move |view, cx| {
        while view
            .update_in(cx, |_, window, _| drag.follow(window))
            .unwrap_or(false)
        {
            Timer::after(FOLLOW_EVERY).await;
        }
    })
    .detach();
}

/// A clip's frames, from its file, in the order GPUI draws pixels (blue, green, red, alpha).
fn pictures(bytes: &'static [u8]) -> Option<Vec<Arc<RenderImage>>> {
    let frames = hutchpet::decode(bytes).ok()?;
    let pictures: Vec<_> = frames
        .into_iter()
        .map(|mut frame| {
            for pixel in frame.buffer_mut().chunks_exact_mut(4) {
                pixel.swap(0, 2);
            }
            Arc::new(RenderImage::new([frame]))
        })
        .collect();
    (!pictures.is_empty()).then_some(pictures)
}

impl Render for PetView {
    fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        div()
            .id("hutchpet")
            .size_full()
            .when_some(self.shown.clone(), |pet, frame| {
                pet.child(img(ImageSource::Render(frame)).size_full())
            })
            .on_mouse_down(
                MouseButton::Left,
                cx.listener(|view, event: &MouseDownEvent, window, _| {
                    view.press = Some(Press {
                        at: event.position,
                        drag: Drag::begin(window),
                    });
                }),
            )
            .on_mouse_move(cx.listener(|view, event: &MouseMoveEvent, window, cx| {
                let Some(press) = view.press.as_ref() else {
                    return;
                };
                let moved = event.position - press.at;
                if event.pressed_button != Some(MouseButton::Left)
                    || f32::from(moved.x).hypot(f32::from(moved.y)) <= DRAG_START
                {
                    return;
                }
                match view.press.take().and_then(|press| press.drag) {
                    Some(drag) => follow(drag, window, cx),
                    None => window.start_window_move(),
                }
            }))
            .on_mouse_up(
                MouseButton::Left,
                cx.listener(|view, _, _, cx| {
                    if view.press.take().is_some() {
                        view.open_agent(cx);
                    }
                }),
            )
            .on_mouse_down(
                MouseButton::Right,
                cx.listener(|view, event: &MouseDownEvent, window, cx| {
                    view.open_menu(event.position, window, cx);
                }),
            )
    }
}
