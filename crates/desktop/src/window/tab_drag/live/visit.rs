//! Dragged tabs in the strips of other windows: they go into a strip the pointer is over at once,
//! move along it, and leave it for this window's strip, a third window's or a window of their own.

use browser_core::{DropAt, TabId};
use gpui::{Bounds, Context, Pixels, Point, Window, WindowHandle, point, px};

use super::{
    BrowserWindow, GRIP, Visit,
    place::{group_into, place},
};
use crate::app::Opening;

use super::super::{Active, forget_remote, maths::Aim, screen};

impl BrowserWindow {
    /// Where tabs are aimed in the strip of the window `target`, with the pointer at `screen` and the
    /// dragged tab's middle `middle` from it, if they are over that strip.
    fn aim_in(
        target: WindowHandle<BrowserWindow>,
        screen: Point<Pixels>,
        middle: Point<Pixels>,
        carried: &[TabId],
        cx: &mut Context<Self>,
    ) -> Option<Aim> {
        target
            .update(cx, |browser, window, _| {
                let local = screen - screen::window_frame(window)?.origin;
                browser.live_aim(local, local + middle, carried)
            })
            .ok()
            .flatten()
    }

    /// The place the tabs first take in the strip of the window `target`, coming into it.
    fn entry_in(
        target: WindowHandle<BrowserWindow>,
        screen: Point<Pixels>,
        middle: Point<Pixels>,
        cx: &mut Context<Self>,
    ) -> Option<DropAt> {
        target
            .update(cx, |browser, window, _| {
                let local = screen - screen::window_frame(window)?.origin;
                browser.entry_place(local + middle)
            })
            .ok()
            .flatten()
    }

    /// How far the dragged tab's middle is from the pointer.
    fn middle_offset(&self) -> Point<Pixels> {
        self.tab_drag
            .active
            .as_ref()
            .map_or(Point::default(), |drag| drag.middle)
    }

    /// The tabs are now in the strip of `target`, as `tabs` there.
    fn start_visit(&mut self, target: WindowHandle<BrowserWindow>, tabs: Vec<TabId>) {
        self.tab_drag.onto_mark = None;
        if let Some(drag) = self.tab_drag.active.as_mut() {
            drag.visit = Some(Visit {
                window: target,
                tabs,
            });
            drag.over = None;
        }
    }

    /// From this window's strip straight into the strip of `target`, which the pointer is over.
    pub(super) fn visit_from_here(
        &mut self,
        target: WindowHandle<BrowserWindow>,
        carried: Vec<TabId>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let Some(screen) = screen::pointer_now(window) else {
            return;
        };
        let at = Self::entry_in(target, screen, self.middle_offset(), cx);
        forget_remote(Some(target), cx);
        if let Ok(arrived) = self.transfer_into(&carried, target, at, window, cx)
            && !arrived.is_empty()
        {
            self.start_visit(target, arrived);
            if self.tabs.iter().next().is_none() {
                self.set_out_of_sight(true, window);
            }
            cx.notify();
        }
    }

    /// The tabs are carried in a window that follows the pointer: over this window's strip again they
    /// come back into it, and over another window's strip they go into that one, at once.
    pub(super) fn carried_moved(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(drag) = self.tab_drag.active.as_ref() else {
            return;
        };
        let (own, away, at, over) = (self.carries_itself(), drag.away, drag.drop, drag.over);
        let Some((from, tabs)) = self.carried_tabs() else {
            return;
        };
        if !own && !away {
            self.end_carrying();
            self.bring_home(from, tabs, at, window, cx);
            return;
        }
        let (Some(target), Some(screen)) = (over, screen::pointer_now(window)) else {
            return;
        };
        let at = Self::entry_in(target, screen, self.middle_offset(), cx);
        forget_remote(Some(target), cx);
        let arrived = if own {
            if !self.can_go_live(&tabs) {
                return;
            }
            self.transfer_into(&tabs, target, at, window, cx).ok()
        } else {
            from.update(cx, |browser, window, cx| {
                browser.transfer_into(&tabs, target, at, window, cx).ok()
            })
            .ok()
            .flatten()
        };
        if let Some(arrived) = arrived.filter(|arrived| !arrived.is_empty()) {
            self.end_carrying();
            if own {
                // This window carried the tabs and now has none: it waits, unseen, for the release.
                self.set_out_of_sight(true, window);
            }
            self.start_visit(target, arrived);
            cx.notify();
        }
    }

    /// The tabs are in another window's strip: they move along it with the pointer, or, once the
    /// pointer has left it, go where it is now.
    pub(super) fn visit_moved(
        &mut self,
        visit: Visit,
        pointer: Point<Pixels>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let Some(screen) = screen::pointer_now(window) else {
            return;
        };
        let middle = self.middle_offset();
        let Some(aim) = Self::aim_in(visit.window, screen, middle, &visit.tabs, cx) else {
            self.leave_visit(visit, pointer, screen, window, cx);
            return;
        };
        let _ = visit.window.update(cx, |browser, _, cx| {
            let changed = place(&mut browser.tabs, &visit.tabs, &aim);
            if changed || browser.tab_drag.onto_mark != aim.onto {
                browser.tab_drag.onto_mark = aim.onto;
                cx.notify();
            }
        });
    }

    /// The pointer has left the strip the tabs visit: back into this window's strip, into the strip
    /// of a third window, or into a window that follows the pointer.
    fn leave_visit(
        &mut self,
        visit: Visit,
        pointer: Point<Pixels>,
        screen: Point<Pixels>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let _ = visit.window.update(cx, |browser, _, cx| {
            browser.tab_drag.onto_mark = None;
            cx.notify();
        });
        let away = self.tab_drag.active.as_ref().is_none_or(|drag| drag.away);
        if !away && self.tabs.iter().next().is_some() {
            let at = self.entry_place(pointer + self.middle_offset());
            self.bring_home(visit.window, visit.tabs, at, window, cx);
            return;
        }
        let skip = Some(visit.window.window_id());
        if let Some((next, at)) = self.strip_under(screen, skip, window, cx) {
            let moved = visit.window.update(cx, |browser, window, cx| {
                browser
                    .transfer_into(&visit.tabs, next, at, window, cx)
                    .ok()
            });
            if let Ok(Some(arrived)) = moved
                && !arrived.is_empty()
            {
                self.start_visit(next, arrived);
            }
            return;
        }
        if self.tabs.iter().next().is_none() {
            // This window gave all its tabs away and waits unseen: they come back to it, and it goes
            // with the pointer again (`carry_with_window`).
            self.bring_home(visit.window, visit.tabs, None, window, cx);
            return;
        }
        let grip = point(px(GRIP.0), px(GRIP.1));
        let frame = Bounds::new(screen - grip, window.bounds().size);
        let opening = Opening::Held {
            frame,
            pointer: screen,
        };
        let opened = visit.window.update(cx, |browser, window, cx| {
            browser.tabs_to_new_window(&visit.tabs, opening, window, cx)
        });
        if let Ok(Some((handle, tabs))) = opened {
            if let Some(drag) = self.tab_drag.active.as_mut() {
                drag.visit = None;
            }
            self.carry_opened(handle, tabs, grip, screen, cx);
        }
    }

    /// The tabs `tabs` of the window `from` come into this window's strip at `at`, once the event at
    /// hand is done (the move goes through this window, which is busy with it now).
    fn bring_home(
        &mut self,
        from: WindowHandle<BrowserWindow>,
        tabs: Vec<TabId>,
        at: Option<DropAt>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let Some(here) = window.window_handle().downcast::<BrowserWindow>() else {
            return;
        };
        if let Some(drag) = self.tab_drag.active.as_mut() {
            drag.pending = true;
            drag.visit = None;
        }
        cx.defer(move |cx| {
            let arrived = from
                .update(cx, |browser, window, cx| {
                    browser.transfer_into(&tabs, here, at, window, cx).ok()
                })
                .ok()
                .flatten()
                .unwrap_or_default();
            let _ = here.update(cx, |browser, window, cx| {
                browser.came_home(arrived, window, cx)
            });
        });
    }

    /// The dragged tabs are back in this window, as `arrived`.
    fn came_home(&mut self, arrived: Vec<TabId>, window: &mut Window, cx: &mut Context<Self>) {
        self.set_out_of_sight(false, window);
        let Some(drag) = self.tab_drag.active.as_mut() else {
            return;
        };
        drag.pending = false;
        if let Some(grab) = arrived.get(drag.grab_index).or(arrived.first()) {
            drag.grab = *grab;
            drag.carried = arrived;
        }
        cx.notify();
    }

    /// The release of a drag whose tabs visit another window's strip: they stay there, a tab they
    /// were let go over the middle of makes a group with them, and this window, if it gave all its
    /// tabs away, closes.
    pub(in crate::window::tab_drag) fn end_visit(
        &mut self,
        visit: Visit,
        middle: Point<Pixels>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let aim = screen::pointer_now(window)
            .and_then(|screen| Self::aim_in(visit.window, screen, middle, &visit.tabs, cx));
        let _ = visit.window.update(cx, |browser, window, cx| {
            if let Some(onto) = aim.and_then(|aim| aim.onto) {
                group_into(&mut browser.tabs, &visit.tabs, &onto);
            }
            browser.tab_drag.onto_mark = None;
            window.activate_window();
            browser.focus_page(window);
            cx.notify();
        });
        self.close_if_given_away(window, cx);
    }

    /// Escape during a drag: the tabs go back where they were, from another window's strip too.
    pub(in crate::window::tab_drag) fn call_off_live(
        &mut self,
        drag: &Active,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.tab_drag.onto_mark = None;
        let Some(visit) = drag.visit.clone() else {
            if !self.carries() {
                drag.home.restore(&mut self.tabs, &drag.carried);
                cx.notify();
            }
            return;
        };
        let _ = visit.window.update(cx, |browser, _, cx| {
            browser.tab_drag.onto_mark = None;
            cx.notify();
        });
        let Some(here) = window.window_handle().downcast::<BrowserWindow>() else {
            return;
        };
        let back = drag.home.back;
        cx.defer(move |cx| {
            let _ = visit.window.update(cx, |browser, window, cx| {
                browser
                    .transfer_into(&visit.tabs, here, back, window, cx)
                    .ok()
            });
            let _ = here.update(cx, |browser, window, _| {
                browser.set_out_of_sight(false, window)
            });
        });
    }

    /// After a drag, this window closes if all its tabs went to another one.
    pub(in crate::window::tab_drag) fn close_if_given_away(
        &mut self,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if self.tabs.iter().next().is_none() {
            self.prepare_to_close(false, cx);
            window.remove_window();
        }
    }
}
