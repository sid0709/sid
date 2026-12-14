//! Tabs dragged out of the strip bring a window along, as Chrome's do.
//!
//! Once a release would take the dragged tabs into a window of their own, they are carried in one
//! that follows the pointer: this window itself when they are all of its tabs, else a window
//! opened for them there and then, with their pages moved into it. Over a strip or a split side
//! of the page again, that window is out of sight, as a release there puts the tabs in that place;
//! let go anywhere else, it stays where it is. Escape puts everything back.
//!
//! The drag stays this window's all along (the window a drag began in keeps the mouse until the
//! button is let go), so this window moves the other one. Only on macOS, where windows and the
//! pointer have places on the screen; elsewhere the tabs go into a window of their own on release.

use std::{cell::Cell, rc::Rc};

use browser_core::{DropAt, TabId};
use gpui::{App, Bounds, Context, Pixels, Point, Window, WindowHandle, point, px};

use super::{Active, BrowserWindow, maths::SplitSide, screen};
use crate::app::{self, Opening};

/// Where the pointer holds a window opened for tabs when where it held the tab is not known: over
/// its first tab, as `new_window_origin` has it.
const GRIP: (f32, f32) = (90., 22.);

/// Where a carried window goes next, and whether it is in sight there.
type Target = Rc<Cell<Option<(Point<Pixels>, bool)>>>;

/// The window dragged tabs are carried in, from the move that first takes them out of every strip
/// until the drag ends.
#[derive(Default)]
pub(crate) struct Carry {
    window: Option<WindowHandle<BrowserWindow>>,
    /// That window is this one: the tabs are all of its tabs.
    own: bool,
    /// The carried tabs, as that window knows them.
    tabs: Vec<TabId>,
    /// Where the pointer holds the window, from its top left corner.
    grip: Point<Pixels>,
    /// Where this window was before it followed the pointer, for Escape.
    home: Option<Point<Pixels>>,
    /// Where the tabs were in this window's strip, for Escape.
    back: Option<DropAt>,
    /// The tabs cannot be carried (one an agent works in, a window in full screen): the release
    /// decides, as without a window that follows.
    refused: bool,
    /// The window for the tabs is being opened, after the move that asked for it.
    opening: bool,
    /// Where the window goes next and whether it is shown there, and whether a move is on its way.
    target: Target,
    moving: Rc<Cell<bool>>,
}

/// Where the carried tabs go when they are let go.
enum Landing {
    /// Back into this window's strip, at this place.
    Back(Option<DropAt>),
    /// Back into this window, beside the tab in front, on this side of a split view.
    Split(SplitSide, Option<TabId>),
    /// Into the strip of another window there.
    Strip,
    /// Nowhere: they stay in the window that carried them.
    Stay,
}

impl BrowserWindow {
    /// The dragged tabs are carried in this window itself.
    pub(super) fn carries_itself(&self) -> bool {
        self.tab_drag.carry.own && self.tab_drag.carry.window.is_some()
    }

    /// The window the dragged tabs are carried in, when it is another one.
    pub(super) fn carried_in(&self) -> Option<WindowHandle<BrowserWindow>> {
        let carry = &self.tab_drag.carry;
        carry.window.filter(|_| !carry.own)
    }

    /// While tabs are dragged: once a release would take them into a window of their own, they are
    /// carried in one, which follows the pointer and is shown while that is so.
    pub(super) fn carry_with_window(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if !cfg!(target_os = "macos") || self.kind.is_private() {
            return;
        }
        let Some(drag) = self.tab_drag.active.as_ref() else {
            return;
        };
        let out = drag.away && drag.split.is_none() && drag.over.is_none();
        let Some(pointer) = screen::pointer_now(window) else {
            return;
        };
        let carry = &self.tab_drag.carry;
        if carry.window.is_some() {
            self.move_carried(pointer, out, cx);
        } else if out && !carry.refused && !carry.opening {
            self.begin_carrying(pointer, window, cx);
        }
    }

    fn begin_carrying(
        &mut self,
        pointer: Point<Pixels>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let Some(drag) = self.tab_drag.active.as_ref() else {
            return;
        };
        if self.tabs.iter().all(|tab| drag.carried.contains(&tab.id)) {
            let frame = screen::window_frame(window);
            let handle = window.window_handle().downcast::<BrowserWindow>();
            let (Some(frame), Some(handle)) = (frame, handle) else {
                return;
            };
            if window.is_fullscreen() {
                self.tab_drag.carry.refused = true;
                return;
            }
            let (grip, tabs) = (drag.started, drag.carried.clone());
            let carry = &mut self.tab_drag.carry;
            carry.window = Some(handle);
            carry.own = true;
            carry.tabs = tabs;
            carry.grip = grip;
            carry.home = Some(frame.origin);
            // The tab is drawn in its place, in the window that goes with it.
            self.tab_drag.hide_chip.set(true);
            cx.notify();
            self.move_carried(pointer, true, cx);
            return;
        }
        let busy = |id: &TabId| self.background_run_owns(*id) || self.foreground_run_owns(*id);
        if drag.carried.iter().any(busy) {
            self.tab_drag.carry.refused = true;
            return;
        }
        // Opened after the event at hand, as a release opens one.
        self.tab_drag.carry.opening = true;
        cx.spawn_in(window, async move |view, cx| {
            let _ = view.update_in(cx, |browser, window, cx| {
                browser.tab_drag.carry.opening = false;
                browser.carry_out(window, cx);
            });
        })
        .detach();
    }

    /// The dragged tabs go into a window opened for them under the pointer, which carries them.
    fn carry_out(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(drag) = self.tab_drag.active.as_ref() else {
            return;
        };
        let out = drag.away && drag.split.is_none() && drag.over.is_none();
        if !out || self.tab_drag.carry.window.is_some() {
            return;
        }
        let Some(pointer) = screen::pointer_now(window) else {
            return;
        };
        let grip = self.grip_in_new_window(drag);
        let carried = drag.carried.clone();
        let back = place_of(&self.tabs.strip_order(), &carried);
        let frame = Bounds::new(pointer - grip, window.bounds().size);
        let opening = Opening::Held { frame, pointer };
        match self.tabs_to_new_window(&carried, opening, window, cx) {
            Some((handle, tabs)) => {
                let carry = &mut self.tab_drag.carry;
                carry.window = Some(handle);
                carry.own = false;
                carry.tabs = tabs;
                carry.grip = grip;
                carry.back = back;
                // In sight where it opened, and kept over this window from now on.
                self.move_carried(pointer, true, cx);
            }
            None => self.tab_drag.carry.refused = true,
        }
    }

    /// Where the pointer holds the window opened for the dragged tabs, from its top left corner:
    /// where it held the grabbed tab, that tab being the first in that window's strip.
    fn grip_in_new_window(&self, drag: &Active) -> Point<Pixels> {
        let placed = self.tab_drag.rects.placed();
        let pinned = |id: TabId| self.tabs.iter().any(|tab| tab.id == id && tab.pinned);
        let Some(grabbed) = placed.iter().find(|place| place.id == drag.grab) else {
            return point(px(GRIP.0), px(GRIP.1));
        };
        let first = placed
            .iter()
            .filter(|place| pinned(place.id) == pinned(grabbed.id))
            .min_by(|a, b| {
                let (a, b) = (a.bounds.origin, b.bounds.origin);
                f32::from(a.y)
                    .total_cmp(&f32::from(b.y))
                    .then(f32::from(a.x).total_cmp(&f32::from(b.x)))
            })
            .unwrap_or(grabbed);
        first.bounds.origin + (drag.started - grabbed.bounds.origin)
    }

    fn move_carried(&mut self, pointer: Point<Pixels>, shown: bool, cx: &mut Context<Self>) {
        let carry = &self.tab_drag.carry;
        let Some(handle) = carry.window else {
            return;
        };
        let origin = app::under_menu_bar(pointer - carry.grip, pointer, cx);
        carry.target.set(Some((origin, shown)));
        move_later(handle, carry.target.clone(), carry.moving.clone(), cx);
    }

    /// The carrying is over: what it was.
    fn end_carrying(&mut self) -> Carry {
        self.tab_drag.hide_chip.set(false);
        std::mem::take(&mut self.tab_drag.carry)
    }

    /// The dragged tabs were let go at `screen`. Returns whether they were carried in a window,
    /// which this then settles: into the strip or split side they were let go over, else where
    /// they are.
    pub(super) fn let_go_carried(
        &mut self,
        drag: &Active,
        screen: Option<Point<Pixels>>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> bool {
        let carry = self.end_carrying();
        let Some(handle) = carry.window else {
            return false;
        };
        if carry.own {
            // Into another window's strip: this window, left empty, goes unseen.
            if drag.over.is_some() {
                self.join_strip_under(&carry.tabs, screen, window, cx);
            }
            if self.tabs.iter().next().is_some() {
                self.set_out_of_sight(false, window);
            }
            return true;
        }
        let landing = if !drag.away {
            Landing::Back(drag.drop)
        } else if let Some(side) = drag.split {
            let front = self.tabs.active().map(|tab| tab.id);
            Landing::Split(side, front)
        } else if drag.over.is_some() {
            Landing::Strip
        } else {
            Landing::Stay
        };
        let here = window.window_handle().downcast::<BrowserWindow>();
        // Settled once this window is done with the release: the tabs may come back to it.
        cx.defer(move |cx| land(handle, here, carry.tabs, landing, screen, cx));
        true
    }

    /// The drag was called off: the carried tabs go back where they were.
    pub(super) fn call_off_carrying(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let carry = self.end_carrying();
        let Some(handle) = carry.window else {
            return;
        };
        if carry.own {
            if let Some(home) = carry.home {
                carry.target.set(Some((home, true)));
                move_later(handle, carry.target, carry.moving, cx);
            }
            return;
        }
        let here = window.window_handle().downcast::<BrowserWindow>();
        let landing = Landing::Back(carry.back);
        cx.defer(move |cx| land(handle, here, carry.tabs, landing, None, cx));
    }

    /// A drag that ended unheard, or a new one: the window that carried tabs stays where it is,
    /// in sight.
    pub(super) fn let_carried_stay(&mut self, cx: &mut Context<Self>) {
        let carry = self.end_carrying();
        if let Some(handle) = carry.window {
            cx.defer(move |cx| {
                let _ = handle.update(cx, |browser, window, _| {
                    browser.set_out_of_sight(false, window)
                });
            });
        }
    }

    /// Keeps the window that carries the dragged tabs, while it is in sight, over this one: the
    /// page this window shows in their place comes forward with it when it first shows.
    pub(in crate::window) fn front_carried(&self, window: &Window, cx: &mut Context<Self>) {
        let Some(handle) = self.carried_in() else {
            return;
        };
        if !self
            .tab_drag
            .carry
            .target
            .get()
            .is_some_and(|(_, shown)| shown)
        {
            return;
        }
        let here = window.window_handle();
        // Ordered outside any GPUI update, as moving is.
        cx.spawn(async move |_, cx| {
            #[cfg(target_os = "macos")]
            macos::bring_over(handle.into(), here, cx);
            #[cfg(not(target_os = "macos"))]
            let _ = (handle, here, cx);
        })
        .detach();
    }

    /// Hides this window, pages and all, while it carries dragged tabs over a place a release
    /// would put them in instead; and shows it again. The pages follow at the next poll.
    pub(in crate::window) fn set_out_of_sight(&mut self, hidden: bool, window: &Window) {
        if self.out_of_sight == hidden {
            return;
        }
        self.out_of_sight = hidden;
        #[cfg(target_os = "macos")]
        macos::set_alpha(window, if hidden { 0. } else { 1. });
        #[cfg(not(target_os = "macos"))]
        let _ = window;
    }
}

/// Puts the carried tabs where they were let go (`landing`), from the window `carried` that has
/// them; `here` is the window of the drag.
fn land(
    carried: WindowHandle<BrowserWindow>,
    here: Option<WindowHandle<BrowserWindow>>,
    tabs: Vec<TabId>,
    landing: Landing,
    screen: Option<Point<Pixels>>,
    cx: &mut App,
) {
    let arrived = carried.update(cx, |browser, window, cx| {
        let split = match landing {
            Landing::Back(at) => {
                bring_back(browser, &tabs, here, at, window, cx);
                None
            }
            Landing::Split(side, front) => {
                let at = front.map(DropAt::After);
                bring_back(browser, &tabs, here, at, window, cx)
                    .and_then(|arrived| arrived.first().map(|tab| (*tab, side)))
            }
            Landing::Strip => {
                if !browser.join_strip_under(&tabs, screen, window, cx) {
                    window.activate_window();
                }
                None
            }
            Landing::Stay => {
                window.activate_window();
                None
            }
        };
        // Left with tabs, the window comes into sight; left empty, it went unseen.
        if browser.tabs.iter().next().is_some() {
            browser.set_out_of_sight(false, window);
        }
        split
    });
    // Back beside the tab in front: the window splits.
    if let (Ok(Some((tab, side))), Some(here)) = (arrived, here) {
        let _ = here.update(cx, |browser, window, cx| {
            browser.split_by_drop(tab, side, window, cx)
        });
    }
}

/// The carried tabs back into the window of the drag, at `at` in its strip. Returns their ids
/// there.
fn bring_back(
    carried: &mut BrowserWindow,
    tabs: &[TabId],
    here: Option<WindowHandle<BrowserWindow>>,
    at: Option<DropAt>,
    window: &mut Window,
    cx: &mut Context<BrowserWindow>,
) -> Option<Vec<TabId>> {
    match carried.transfer_into(tabs, here?, at, window, cx) {
        Ok(arrived) => Some(arrived),
        Err(error) => {
            carried.context_error("Could not move the tab", &error.to_string(), window, cx);
            None
        }
    }
}

/// Puts the carried window at its latest target, in sight there or not, once the event at hand
/// is done: moving a window tells GPUI, which must not be busy then. Moves asked for meanwhile
/// come to one.
fn move_later(
    handle: WindowHandle<BrowserWindow>,
    target: Target,
    moving: Rc<Cell<bool>>,
    cx: &mut App,
) {
    if moving.replace(true) {
        return;
    }
    cx.spawn(async move |cx| {
        moving.set(false);
        let Some((origin, shown)) = target.get() else {
            return;
        };
        let _ = handle.update(cx, |browser, window, _| {
            browser.set_out_of_sight(!shown, window)
        });
        #[cfg(target_os = "macos")]
        macos::place(handle.into(), origin, cx);
        #[cfg(not(target_os = "macos"))]
        let _ = origin;
    })
    .detach();
}

/// Where tabs taken out of a strip of `order` go back to: before the first tab after them that
/// stays, else after the last one before them.
pub(super) fn place_of(order: &[TabId], carried: &[TabId]) -> Option<DropAt> {
    let last = order.iter().rposition(|id| carried.contains(id))?;
    let stays = |id: &&TabId| !carried.contains(id);
    order[last + 1..]
        .iter()
        .find(stays)
        .map(|id| DropAt::Before(*id))
        .or_else(|| {
            order[..last]
                .iter()
                .rev()
                .find(stays)
                .map(|id| DropAt::After(*id))
        })
}

#[cfg(target_os = "macos")]
mod macos {
    #![allow(unexpected_cfgs)]

    use cocoa::{
        base::{id, nil},
        foundation::NSRect,
    };
    use gpui::{AnyWindowHandle, AsyncApp, Bounds, Pixels, Point, Window, px, size};
    use objc::{msg_send, sel, sel_impl};
    use raw_window_handle::{HasWindowHandle, RawWindowHandle};

    fn ns_window(window: &Window) -> Option<id> {
        let RawWindowHandle::AppKit(handle) = HasWindowHandle::window_handle(window).ok()?.as_raw()
        else {
            return None;
        };
        let view: id = handle.ns_view.as_ptr().cast();
        // SAFETY: GPUI's view, live on the main thread.
        let ns_window: id = unsafe { msg_send![view, window] };
        (!ns_window.is_null()).then_some(ns_window)
    }

    /// Puts the window `top` in front of the window `under` when it is behind it.
    pub(super) fn bring_over(top: AnyWindowHandle, under: AnyWindowHandle, cx: &mut AsyncApp) {
        let find = |handle: AnyWindowHandle, cx: &mut AsyncApp| {
            handle
                .update(cx, |_, window, _| ns_window(window))
                .ok()
                .flatten()
        };
        let (Some(top), Some(under)) = (find(top, cx), find(under, cx)) else {
            return;
        };
        // SAFETY: Both windows, just seen alive, on the main thread, outside GPUI's updates.
        unsafe {
            let above: isize = msg_send![top, orderedIndex];
            let below: isize = msg_send![under, orderedIndex];
            if above > below {
                let _: () = msg_send![top, orderFront: nil];
            }
        }
    }

    /// How see-through the window is: 0 out of sight, 1 in it.
    pub(super) fn set_alpha(window: &Window, alpha: f64) {
        let Some(ns_window) = ns_window(window) else {
            return;
        };
        // SAFETY: The window, alive, on the main thread. Its alpha calls nothing back.
        unsafe {
            let _: () = msg_send![ns_window, setAlphaValue: alpha];
        }
    }

    /// Puts the window's top left corner at `origin` (from the top left corner of the primary
    /// display), keeping its size. Called outside any GPUI update: moving a window tells GPUI.
    pub(super) fn place(handle: AnyWindowHandle, origin: Point<Pixels>, cx: &mut AsyncApp) {
        let Ok(Some(ns_window)) = handle.update(cx, |_, window, _| ns_window(window)) else {
            return;
        };
        // SAFETY: The window, just seen alive, on the main thread, outside GPUI's updates.
        unsafe {
            let frame: NSRect = msg_send![ns_window, frame];
            let bounds: Bounds<Pixels> = Bounds::new(
                origin,
                size(px(frame.size.width as f32), px(frame.size.height as f32)),
            );
            let rect = crate::window::screen::appkit_frame(bounds);
            let moved = (rect.origin.x - frame.origin.x).abs() >= 0.5
                || (rect.origin.y - frame.origin.y).abs() >= 0.5;
            if moved {
                let _: () = msg_send![ns_window, setFrameOrigin: rect.origin];
            }
        }
    }
}
