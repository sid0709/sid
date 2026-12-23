//! Moving the window by the parts of its chrome that are made for it.
//!
//! On macOS a window with a transparent title bar moves when a press in the strip where the title
//! bar would be is dragged, whatever is drawn there. A press on the address bar's text never
//! reached it: the window followed the pointer, and the text could not be selected by dragging.
//! So the window's view is told that a press on it does not move the window, and the places that
//! should move it, the empty parts of the toolbar and of the sidebars, say so themselves: a
//! [`handle`] starts the drag when it is pressed, and zooms the window when it is pressed twice,
//! as a title bar does. What is not a handle is the app's own, in whatever strip it lies.
//!
//! On macOS the move is Sid's own: the system's drag (`performWindowDragWithEvent:`) lost the spot
//! the window was held by when the pointer crossed to a display of another scale, and the window
//! ended up under a different part of the pointer. Sid keeps how far the pointer was from the
//! window's corner when it was pressed, in the screen's own points, and puts the window that far
//! from the pointer for as long as the button is down: once a frame of the display the window is
//! on, from a display link. A timer that kept to no display moved the window by uneven steps on a
//! 120 Hz screen, one frame one step and the next two, and the window shook under the pointer.
//!
//! Where the platform moves windows by itself (Windows reads a handle as the title bar) the press
//! is left to it.
//!
//! The sidebars are the window's frame as much as the toolbar is: every place in them that holds
//! nothing moves the window, the padding round them and the room between their parts included.
//! A handle lies [`under`] each of them, as big as it, and what is laid over the handle and is
//! pressed for itself, a tab, a button, a list of tabs, keeps its press ([`KeepsPress`]). GPUI
//! hands a press to everything under the pointer, from the front back, so the handle hears a press
//! on a tab after the tab does: a press that was kept is let go by the handle, and only a press on
//! nothing moves the window. Keeping a press stops nothing else from hearing it, the tab's own
//! listeners included, which run in an order of their own.

use std::cell::Cell;

use gpui::{App, Div, MouseButton, MouseDownEvent, Window, div, prelude::*};

thread_local! {
    /// The press going on was kept by what it was on, and is no handle's to move the window by.
    /// A handle under the pointer forgets the last press as a new one begins (in the capture
    /// phase, which runs before what is in front of it hears the press), so nothing is kept past
    /// the press it was for.
    static KEPT: Cell<bool> = const { Cell::new(false) };
}

/// An empty part of the window's chrome that moves the window when it is dragged, and zooms it
/// when it is pressed twice, as a title bar does. What lies in it must not take a press itself,
/// or the window would move as well: a handle holds words and pictures, and no buttons, or the
/// buttons keep their presses ([`KeepsPress`]).
pub(crate) fn handle() -> Div {
    handle_doing(press)
}

/// A handle that lies under a part of the chrome, as big as it: the part's padding, the room
/// between what it holds and what it leaves empty move the window. It goes before what it lies
/// under, and what is pressed for itself over it keeps its presses ([`KeepsPress`]).
pub(crate) fn under() -> Div {
    handle().absolute().inset_0()
}

/// A handle that does `what` with a press that comes to it and was not kept, and then keeps the
/// press itself: a handle under one, as [`under`] puts there, does not take it as well, and the
/// window does not zoom twice for a double press, back to where it was.
fn handle_doing(what: impl Fn(&MouseDownEvent, &mut Window, &mut App) + 'static) -> Div {
    div()
        .window_control_area(gpui::WindowControlArea::Drag)
        .capture_any_mouse_down(|_, _, _| KEPT.set(false))
        .on_mouse_down(MouseButton::Left, move |event, window, cx| {
            if !KEPT.replace(true) {
                what(event, window, cx);
            }
        })
}

/// What lies over a handle and is pressed for itself, a button or a tab, or a part such as the
/// list of tabs that is made of those: a press on it is its own, and the handle under it lets the
/// press go, so the window stays where it is while a tab is dragged or a button pressed. A handle
/// in it moves the window all the same. The press goes on to everything else that listens for it.
pub(crate) trait KeepsPress: InteractiveElement + Sized {
    fn keeps_press(self) -> Self {
        self.on_mouse_down(MouseButton::Left, |_, _, _| keep())
    }
}

/// Keeps the press going on, for a listener that takes only some of the presses on it.
pub(crate) fn keep() {
    KEPT.set(true);
}

impl<E: InteractiveElement + Sized> KeepsPress for E {}

/// A press begins where no handle is: what was kept of the one before is forgotten, as a handle does it.
pub(crate) fn forget() {
    KEPT.set(false);
}

/// Whether what the press going on is on has kept it.
pub(crate) fn kept() -> bool {
    KEPT.get()
}

/// The window is being moved by a handle, and the pointer has left the place it was pressed at.
pub(crate) fn moving() -> bool {
    #[cfg(target_os = "macos")]
    return macos::moving();
    #[cfg(not(target_os = "macos"))]
    false
}

/// A press on a handle: the window follows the pointer, or zooms when pressed twice. Full Agent's top bar, which
/// knows nothing of the window, is given this for its empty places (`window/panes.rs`).
pub(crate) fn press(event: &MouseDownEvent, window: &mut Window, _: &mut App) {
    if event.click_count >= 2 {
        // The first press of the two began a drag; the window it held is about to change size.
        #[cfg(target_os = "macos")]
        macos::cancel();
        window.titlebar_double_click();
    } else {
        note("a handle began moving the window");
        begin(window);
    }
}

/// Says in the diagnostics log that the window is being moved, or that it was told to stay put,
/// for the first few times in a run: what moved a window that should not have moved is told by
/// whether this line is there while a tab is dragged.
pub(crate) fn note(what: &str) {
    use std::sync::atomic::{AtomicUsize, Ordering};

    static LINES: AtomicUsize = AtomicUsize::new(0);
    if LINES.fetch_add(1, Ordering::Relaxed) < 80 {
        engine_cef::diagnostic("window", what);
    }
}

/// A press on something that is not a handle, a tab above all, is no move of the window: if a
/// handle began one, it ends here, and the system is told that the window stays where it is.
pub(crate) fn hold(window: &Window) {
    #[cfg(target_os = "macos")]
    {
        macos::cancel();
        macos::pin(window);
    }
    #[cfg(not(target_os = "macos"))]
    let _ = window;
}

/// Takes from the system the right to move the window by what is pressed in it. The window moves
/// by its handles, which Sid follows to the pointer itself (`setFrameOrigin:`, which this does
/// not stop); a press on a tab, the address bar or a page is never to take the window along,
/// whatever AppKit makes of the strip across the top of a window with a transparent title bar.
/// Asking the window's view not to pass a press on (`adopt`) was not enough to keep tabs from
/// moving the window: the window's own content view lies under it.
pub(crate) fn pin(window: &Window) {
    #[cfg(target_os = "macos")]
    macos::pin(window);
    #[cfg(not(target_os = "macos"))]
    let _ = window;
}

/// Starts moving the window with the pointer, for the press being handled.
#[cfg(target_os = "macos")]
fn begin(window: &Window) {
    macos::begin(window);
}

/// Starts moving the window with the pointer, for the press being handled.
#[cfg(not(target_os = "macos"))]
fn begin(window: &Window) {
    window.start_window_move();
}

/// What a window keeps for as long as it takes part. On macOS it is its view's word that a press
/// on it does not move the window; elsewhere it holds nothing.
pub(crate) struct Adopted {
    #[cfg(target_os = "macos")]
    view: Option<usize>,
}

/// Has the window move by its handles only.
pub(crate) fn adopt(window: &Window) -> Adopted {
    Adopted {
        #[cfg(target_os = "macos")]
        view: macos::adopt(window),
    }
}

#[cfg(target_os = "macos")]
impl Drop for Adopted {
    fn drop(&mut self) {
        if let Some(view) = self.view {
            macos::release(view);
        }
    }
}

#[cfg(target_os = "macos")]
mod macos;

#[cfg(test)]
mod tests {
    use std::{cell::RefCell, rc::Rc};

    use gpui::{
        AnyElement, Context, Modifiers, Render, TestAppContext, VisualTestContext, point, px,
    };

    use super::*;

    type Log = Rc<RefCell<Vec<&'static str>>>;

    /// A view that draws what a test gives it.
    struct Harness(Box<dyn Fn() -> AnyElement>);

    impl Render for Harness {
        fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
            (self.0)()
        }
    }

    fn noting(
        log: &Log,
        what: &'static str,
    ) -> impl Fn(&MouseDownEvent, &mut Window, &mut App) + 'static {
        let log = log.clone();
        move |_, _, _| log.borrow_mut().push(what)
    }

    /// A part of the chrome 400 wide, as the sidebar is: a handle under it that notes the presses
    /// that come to it, and over that, 100 wide each, a button that keeps its press, words that
    /// take none, a handle of its own, and a list that keeps its presses with a row in it.
    fn part(log: &Log) -> AnyElement {
        let clicked = log.clone();
        div()
            .relative()
            .w(px(400.))
            .h(px(100.))
            .flex()
            .child(handle_doing(noting(log, "frame")).absolute().inset_0())
            .child(
                div()
                    .id("button")
                    .w(px(100.))
                    .h_full()
                    .on_mouse_down(MouseButton::Left, noting(log, "button"))
                    .on_click(move |_, _, _| clicked.borrow_mut().push("clicked"))
                    .keeps_press(),
            )
            .child(div().w(px(100.)).h_full().child("words"))
            .child(handle_doing(noting(log, "handle")).w(px(100.)).h_full())
            .child(
                div().w(px(100.)).h_full().keeps_press().child(
                    div()
                        .h(px(30.))
                        .on_mouse_down(MouseButton::Left, noting(log, "row")),
                ),
            )
            .into_any_element()
    }

    fn drawn<'a>(app: &'a mut TestAppContext, log: &Log) -> &'a mut VisualTestContext {
        let log = log.clone();
        let (_, cx) = app.add_window_view(move |_, _| Harness(Box::new(move || part(&log))));
        cx
    }

    /// What a press at `x`, `y` came to, from the front back.
    fn press(cx: &mut VisualTestContext, log: &Log, x: f32, y: f32) -> Vec<&'static str> {
        log.borrow_mut().clear();
        let at = point(px(x), px(y));
        cx.simulate_mouse_move(at, None, Modifiers::none());
        cx.simulate_mouse_down(at, MouseButton::Left, Modifiers::none());
        cx.simulate_mouse_up(at, MouseButton::Left, Modifiers::none());
        log.borrow().clone()
    }

    #[test]
    fn a_press_on_what_holds_nothing_comes_to_the_handle_under_it() {
        let mut app = TestAppContext::single();
        let log = Log::default();
        let cx = drawn(&mut app, &log);
        assert_eq!(press(cx, &log, 150., 50.), ["frame"]);
        // The room in the list under its row is the list's.
        assert_eq!(press(cx, &log, 350., 80.), Vec::<&str>::new());
    }

    #[test]
    fn a_button_keeps_its_press_and_is_still_clicked() {
        let mut app = TestAppContext::single();
        let log = Log::default();
        let cx = drawn(&mut app, &log);
        // The button hears its own press, and the press after it on nothing moves the window.
        assert_eq!(press(cx, &log, 50., 50.), ["button", "clicked"]);
        assert_eq!(press(cx, &log, 150., 50.), ["frame"]);
        assert_eq!(press(cx, &log, 350., 10.), ["row"]);
        assert_eq!(press(cx, &log, 150., 50.), ["frame"]);
    }

    #[test]
    fn what_keeps_only_the_presses_on_its_words_leaves_the_rest_to_the_window() {
        let mut app = TestAppContext::single();
        let log = Log::default();
        let (_, cx) = app.add_window_view({
            let log = log.clone();
            move |_, _| {
                Harness(Box::new(move || {
                    // As the chat's words: one listener over all of it, which keeps a press on
                    // its left half, where the words are.
                    let words = log.clone();
                    div()
                        .relative()
                        .w(px(400.))
                        .h(px(100.))
                        .child(handle_doing(noting(&log, "frame")).absolute().inset_0())
                        .child(div().size_full().on_mouse_down(
                            MouseButton::Left,
                            move |event, _, _| {
                                words.borrow_mut().push("words");
                                if event.position.x < px(200.) {
                                    keep();
                                }
                            },
                        ))
                        .into_any_element()
                }))
            }
        });
        assert_eq!(press(cx, &log, 100., 50.), ["words"]);
        assert_eq!(press(cx, &log, 300., 50.), ["words", "frame"]);
    }

    #[test]
    fn a_handle_over_the_handle_under_it_takes_the_press_alone() {
        let mut app = TestAppContext::single();
        let log = Log::default();
        let cx = drawn(&mut app, &log);
        // Not twice, which would zoom the window and zoom it back for a double press.
        assert_eq!(press(cx, &log, 250., 50.), ["handle"]);
    }
}
