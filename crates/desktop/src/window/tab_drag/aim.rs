use super::*;

impl BrowserWindow {
    /// While the pointer is away from this window's strip and over the strip of another window of
    /// the profile, that window shows where the tabs would land.
    pub(super) fn aim_remote(&mut self, window: &Window, cx: &mut Context<Self>) {
        let Some(drag) = self.tab_drag.active.as_ref() else {
            return;
        };
        // Tabs in another window's strip, or on their way to one, are there already: no strip
        // shows where they would land.
        if drag.visit.is_some() || drag.pending {
            forget_remote(drag.over, cx);
            if let Some(drag) = self.tab_drag.active.as_mut() {
                drag.over = None;
            }
            return;
        }
        let (previous, away) = (drag.over, drag.away);
        // The window the tabs are carried in is under the pointer, and no place to drop them.
        let skip = self.carried_in().map(|handle| handle.window_id());
        let found = (away && !self.kind.is_private())
            .then(|| screen::pointer_now(window))
            .flatten()
            .and_then(|screen| self.strip_under(screen, skip, window, cx));
        let same = previous.map(|handle| handle.window_id())
            == found.as_ref().map(|(handle, _)| handle.window_id());
        if !same {
            forget_remote(previous, cx);
        }
        if let Some((handle, at)) = found {
            let _ = handle.update(cx, |browser, _, cx| {
                if browser.tab_drag.remote != at {
                    browser.tab_drag.remote = at;
                    cx.notify();
                }
            });
        }
        if let Some(drag) = self.tab_drag.active.as_mut() {
            drag.over = found.map(|(handle, _)| handle);
        }
    }

    /// Works out where a release at `pointer` would put the carried tabs. Returns whether that
    /// is another answer than before.
    pub(super) fn aim_drop(&mut self, pointer: Point<Pixels>) -> bool {
        let Some(drag) = self.tab_drag.active.as_ref() else {
            return false;
        };
        // Tabs that went into another window land where they are let go; these are none of the
        // strip's to keep the pinned tabs in front of.
        let elsewhere = self.carried_in().is_some();
        let (drop, away) = match self.tab_drag.rects.strip.get() {
            // Carried with this window, the tabs are away from wherever its strip goes.
            _ if self.carries_itself() => (None, true),
            _ if !maths::is_drag(drag.started, pointer) => (None, false),
            Some(strip) if maths::in_reach(strip, pointer, self.tab_drag.rects.across.get()) => (
                // The place the tabs would really land in, with the pinned tabs kept in front.
                maths::slot(&self.tab_drag.rects.placed(), &drag.carried, pointer).and_then(|at| {
                    match elsewhere {
                        true => Some(at),
                        false => self.tabs.landing(&drag.carried, at),
                    }
                }),
                false,
            ),
            Some(_) => (None, true),
            None => (None, false),
        };
        let split = (away && !self.carries_itself())
            .then(|| self.split_side_at(&drag.carried, pointer))
            .flatten();
        let changed = drag.drop != drop || drag.away != away || drag.split != split;
        if let Some(drag) = self.tab_drag.active.as_mut() {
            drag.drop = drop;
            drag.away = away;
            drag.split = split;
        }
        changed
    }

    /// Scrolls the strip while a tab is held at one of its ends, a step at a time, until the drag
    /// is over.
    pub(super) fn scroll_while_dragging(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        cx.spawn_in(window, async move |view, cx| {
            loop {
                Timer::after(TICK).await;
                let more = view.update_in(cx, |browser, window, cx| {
                    browser.dwell_tick(window, cx);
                    browser.tab_drag_tick(window.mouse_position(), cx)
                });
                if !matches!(more, Ok(true)) {
                    break;
                }
            }
        })
        .detach();
    }

    fn tab_drag_tick(&mut self, pointer: Point<Pixels>, cx: &mut Context<Self>) -> bool {
        if self.tab_drag.active.is_none() {
            // A drag that ended without a release this window heard: a window that carried its
            // tabs stays where it went.
            self.let_carried_stay(cx);
            return false;
        }
        if !cx.has_active_drag() {
            return false;
        }
        // Carried with this window, the tab stays over its strip, which has no end to scroll to; in
        // another window's strip it is that window's to scroll.
        if self.carries_itself()
            || self
                .tab_drag
                .active
                .as_ref()
                .is_some_and(|drag| drag.visit.is_some())
        {
            return true;
        }
        let rects = &self.tab_drag.rects;
        if let (Some(viewport), Some(strip)) = (rects.viewport.get(), rects.strip.get())
            && maths::in_reach(strip, pointer, rects.across.get())
        {
            // The sidebar's list scrolls down, the strip across the top scrolls along.
            let list = rects.scroller.borrow().clone();
            let step = match &list {
                Some(_) => maths::scroll_step(
                    f32::from(pointer.y),
                    f32::from(viewport.top()),
                    f32::from(viewport.bottom()),
                ),
                None => maths::scroll_step(
                    f32::from(pointer.x),
                    f32::from(viewport.left()),
                    f32::from(viewport.right()),
                ),
            };
            let moved = match &list {
                Some(list) => step != 0. && scroll_down_by(list, step),
                None => step != 0. && self.horizontal_tab_scroll.scroll_by(step),
            };
            if moved {
                self.aim_drop(pointer);
                cx.notify();
            }
        }
        true
    }
}

/// Scrolls a list down by `delta` px (up when negative). Returns whether it moved.
pub(super) fn scroll_down_by(list: &ScrollHandle, delta: f32) -> bool {
    let furthest = f32::from(list.max_offset().height).max(0.);
    let offset = -f32::from(list.offset().y);
    let next = (offset + delta).clamp(0., furthest);
    if (next - offset).abs() < 0.01 {
        return false;
    }
    list.set_offset(point(list.offset().x, px(-next)));
    true
}
