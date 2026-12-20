use super::*;

impl BrowserWindow {
    /// How a tab is drawn beyond itself.
    pub(crate) fn tab_look(&self, id: TabId, axis: Axis) -> Look {
        let drag = self.tab_drag.active.as_ref();
        // The tabs dragged in this strip are already where a release would put them: only a strip
        // that tabs from another window are shown landing in, when they cannot come into it as they
        // are dragged (one an agent works in), draws the line of where they would land.
        let edge = self
            .tab_drag
            .remote
            .filter(|at| at.tab() == id)
            .map(|at| match at {
                DropAt::Before(_) => Edge::Before,
                DropAt::After(_) => Edge::After,
            });
        // Carried with its window, a tab stays as it is in the strip.
        let carried = drag.is_some_and(|drag| drag.carried.contains(&id) && drag.visit.is_none())
            && !self.carries_itself();
        Look {
            picked: self.tabs.is_selected(id),
            carried,
            edge,
            onto: self.tab_drag.onto_mark == Some(maths::Onto::Tab(id)),
            rects: self.tab_drag.rects.clone(),
            axis,
        }
    }

    /// The tab the drag going on grabbed, as this window knows it now: dragged into another window and
    /// back, a tab has a new id. `fallback` is the id the drag began with.
    pub(crate) fn dragged_grab(&self, fallback: TabId) -> TabId {
        self.tab_drag
            .active
            .as_ref()
            .filter(|drag| drag.visit.is_none())
            .map_or(fallback, |drag| drag.grab)
    }

    /// The tabs in the order they are shown in, for a range picked from one to another: the
    /// strip's order, or the sidebar's when its list is on show.
    pub(in crate::window) fn shown_tab_order(&self) -> Vec<TabId> {
        let strip = self.tabs.strip_order();
        let listed = self.tab_drag.rects.listed.borrow();
        if listed.is_empty() {
            return strip;
        }
        let pinned = |id: &TabId| self.tabs.iter().any(|tab| tab.id == *id && tab.pinned);
        let mut order: Vec<TabId> = strip.iter().copied().filter(pinned).collect();
        for id in listed.iter().chain(&strip) {
            // A tab opened since the list was drawn comes last, from the strip.
            if strip.contains(id) && !order.contains(id) {
                order.push(*id);
            }
        }
        order
    }

    /// A press on a tab: the start of a click or of a drag.
    pub(in crate::window) fn note_press(
        &mut self,
        tab: TabId,
        at: Point<Pixels>,
        in_selection: bool,
    ) {
        // A drag that was never let go of, by a release this window did not see, ends here.
        self.tab_drag.active = None;
        self.tab_drag.remote = None;
        self.tab_drag.press = Some(Press {
            tab,
            at,
            in_selection,
        });
    }

    /// The click that ends a press on a picked tab, which ends the picking. Returns whether the
    /// press was one.
    pub(in crate::window) fn end_press(&mut self, tab: TabId) -> Option<bool> {
        let press = self.tab_drag.press.take()?;
        Some(press.tab == tab && press.in_selection)
    }

    /// The pointer moved far enough on a tab for a drag to begin. Returns how many tabs it carries.
    pub(crate) fn begin_tab_drag(&mut self, grab: TabId, cx: &mut Context<Self>) -> usize {
        // A window an earlier drag carried stays where it went.
        self.let_carried_stay(cx);
        // The two halves of a split view are dragged as one, in the order of the strip.
        let targets = self.tabs.with_split_partners(&self.tabs.targets(grab));
        let carried: Vec<TabId> = self
            .tabs
            .strip_order()
            .into_iter()
            .filter(|id| targets.contains(id))
            .collect();
        super::drag::note(&format!("{} tab(s) are being dragged", carried.len()));
        let press = self.tab_drag.press.take();
        let started = press.as_ref().map_or(Point::default(), |press| press.at);
        let in_selection = press.is_some_and(|press| press.in_selection);
        let grab_index = carried.iter().position(|id| *id == grab).unwrap_or(0);
        let home = live::Home::of(&self.tabs, &carried);
        // The middle of the grabbed tab as the last frame drew it, from where it was pressed.
        let middle = self
            .tab_drag
            .rects
            .placed()
            .iter()
            .find(|place| place.id == grab)
            .map_or(Point::default(), |place| place.bounds.center() - started);
        self.tab_drag.onto_mark = None;
        self.tab_drag.active = Some(Active {
            grab,
            carried: carried.clone(),
            started,
            in_selection,
            drop: None,
            away: false,
            split: None,
            consumed: false,
            ticking: false,
            over: None,
            grab_index,
            visit: None,
            middle,
            home,
            pending: false,
        });
        self.hide_tab_preview(cx);
        // The keyboard is the window's, so that Escape reaches it, and not the page's.
        self.engine.focus(false);
        cx.notify();
        carried.len()
    }

    /// The pointer moved with a tab dragged: where a release would put it.
    pub(crate) fn tab_drag_moved(
        &mut self,
        event: &DragMoveEvent<DraggedTab>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if self.tab_drag.active.is_none() {
            return;
        }
        if self.tab_drag.active.as_mut().is_some_and(|drag| {
            let first = !drag.ticking;
            drag.ticking = true;
            first
        }) {
            self.scroll_while_dragging(window, cx);
        }
        if self.aim_drop(event.event.position) {
            cx.notify();
        }
        self.aim_remote(window, cx);
        // The tabs land where the pointer is, here or in another window, before a window that
        // carries them follows the pointer.
        self.land_live(event.event.position, window, cx);
        self.carry_with_window(window, cx);
    }
}
