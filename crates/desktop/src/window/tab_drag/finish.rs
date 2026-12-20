use super::*;

impl BrowserWindow {
    /// Escape during a drag: the tabs stay where they are, or go back there from the window that
    /// carried them.
    pub(crate) fn cancel_tab_drag(&mut self, window: &mut Window, cx: &mut Context<Self>) -> bool {
        let drag = self.tab_drag.active.take();
        let was = drag.is_some();
        self.tab_drag.press = None;
        // Tabs moved as they were dragged go back first: from another window's strip, or to their
        // place and group here.
        if let Some(drag) = &drag {
            self.call_off_live(drag, window, cx);
        }
        self.call_off_carrying(window, cx);
        forget_remote(drag.and_then(|drag| drag.over), cx);
        if was {
            DraggingTab::take(cx);
            cx.stop_active_drag(window);
            self.focus_page(window);
            cx.notify();
        }
        was
    }

    /// Something else (a workspace's button) took the tabs that were dropped.
    pub(crate) fn tab_drop_taken(&mut self) {
        if let Some(drag) = self.tab_drag.active.as_mut() {
            drag.consumed = true;
        }
    }

    /// The pointer was let go with a tab dragged, at `pointer` in this window and at `screen` on
    /// the screen, where the platform says so.
    pub(crate) fn end_tab_drag(
        &mut self,
        pointer: Point<Pixels>,
        screen: Option<Point<Pixels>>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.tab_drag.press = None;
        let Some(drag) = self.tab_drag.active.take() else {
            self.let_carried_stay(cx);
            return;
        };
        forget_remote(drag.over, cx);
        // Tabs carried in another window leave the keyboard to wherever they land.
        if self.carried_in().is_none() {
            self.focus_page(window);
        }
        cx.notify();
        if drag.consumed {
            self.let_carried_stay(cx);
            return;
        }
        // Tabs in another window's strip are there to stay.
        if let Some(visit) = drag.visit.clone() {
            super::drag::note("tabs let go in another window's strip");
            self.tab_drag.onto_mark = None;
            self.end_visit(visit, drag.middle, window, cx);
            return;
        }
        // Where the pointer is now, which may not be where it was when it last moved.
        self.tab_drag.active = Some(drag);
        self.aim_drop(pointer);
        let Some(drag) = self.tab_drag.active.take() else {
            return;
        };
        super::drag::note(&format!(
            "tabs let go: in the strip {}, dropped at {:?}, taken out {}",
            !drag.away, drag.drop, drag.away
        ));
        // Carried in a window, the tabs land where it says.
        if self.let_go_carried(&drag, screen, window, cx) {
            return;
        }
        if !maths::is_drag(drag.started, pointer) {
            // A click that moved a little: what a click on a picked tab does.
            if drag.in_selection {
                self.show_only(drag.grab, window, cx);
            }
            return;
        }
        if !drag.away {
            // The tabs took their place as they went; let go over the middle of a tab with no group,
            // they make one with it.
            if let Some(at) = drag.drop
                && self.tabs.move_tabs(&drag.carried, at)
            {
                cx.notify();
            }
            self.end_here(&drag.carried, pointer + drag.middle, cx);
            return;
        }
        self.tab_drag.onto_mark = None;
        if let (Some(side), [tab]) = (drag.split, drag.carried.as_slice()) {
            self.split_by_drop(*tab, side, window, cx);
            return;
        }
        self.leave_strip(drag.carried, screen, window, cx);
    }

    /// Where a tab dropped at `local`, in this window's own measure, would land, if it is over this
    /// window's strip. For a window that tabs are dragged into from another.
    pub(in crate::window) fn drop_target(&self, local: Point<Pixels>) -> Option<Option<DropAt>> {
        let strip = self.tab_drag.rects.strip.get()?;
        maths::over_strip(strip, local).then(|| {
            maths::slot(&self.tab_drag.rects.placed(), &[], local)
                .map(|at| self.tabs.outside_split(at))
        })
    }
}

/// The other window stops showing where tabs dragged from this one would land.
pub(super) fn forget_remote(
    over: Option<WindowHandle<BrowserWindow>>,
    cx: &mut Context<BrowserWindow>,
) {
    if let Some(handle) = over {
        let _ = handle.update(cx, |browser, _, cx| {
            browser.tab_drag.remote = None;
            cx.notify();
        });
    }
}

/// Where on the screen a window of its own, for tabs let go at `screen`, starts: the pointer lands
/// over the first of its tabs.
pub(in crate::window) fn new_window_origin(screen: Point<Pixels>) -> Point<Pixels> {
    point(screen.x - px(90.), screen.y - px(22.))
}
