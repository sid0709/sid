use super::*;

impl BrowserWindow {
    /// Escape during a drag: the tabs stay where they are.
    pub(crate) fn cancel_tab_drag(&mut self, window: &mut Window, cx: &mut Context<Self>) -> bool {
        let drag = self.tab_drag.active.take();
        let was = drag.is_some();
        self.tab_drag.press = None;
        self.end_tear_off(false, cx);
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
            self.end_tear_off(false, cx);
            return;
        };
        forget_remote(drag.over, cx);
        self.focus_page(window);
        cx.notify();
        if drag.consumed {
            self.end_tear_off(false, cx);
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
        // Out of the strip, and not into a split view: the tabs leave it, into the window that
        // followed the pointer here, which stays over the one that opens a moment.
        let leaves = maths::is_drag(drag.started, pointer)
            && drag.away
            && !(drag.split.is_some() && drag.carried.len() == 1);
        self.end_tear_off(leaves, cx);
        if !maths::is_drag(drag.started, pointer) {
            // A click that moved a little: what a click on a picked tab does.
            if drag.in_selection {
                self.show_only(drag.grab, window, cx);
            }
            return;
        }
        if !drag.away {
            if let Some(at) = drag.drop
                && self.tabs.move_tabs(&drag.carried, at)
            {
                cx.notify();
            }
            return;
        }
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
        maths::over_strip(strip, local)
            .then(|| maths::slot(&self.tab_drag.rects.placed(), &[], local))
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
