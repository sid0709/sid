//! Dragged tabs land as the pointer goes, as Chrome's do, and there is no line of where a release
//! would put them: the tabs are there already.
//!
//! What decides is the middle of the dragged tab (the pointer and where on the tab it was taken),
//! as the owner put it: with that middle between a quarter and three quarters of the way along a tab
//! with no group, or along a whole group the tabs are not in, the tabs would be grouped with it, and
//! that tab or that group's head is ringed; let go there, they make a group with the tab, or go into
//! the group (`place.rs`). Anywhere else they take the place they are over at once, inside their own
//! group as well, where no group is made: a group holds no group.
//!
//! Over the strip of another window of the profile they move into that window's strip at once (a
//! [`Visit`], `visit.rs`), and go on moving there; over this window's strip again, or out of every
//! strip, they come back here or into a window that follows the pointer (`carry.rs`). The drag stays
//! this window's all along: it is the one that hears the pointer, so it moves the tabs in the
//! others. A window whose tabs all went elsewhere stays, out of sight, until the drag is over.

mod place;
#[cfg(test)]
mod tests;
mod visit;

use browser_core::{DropAt, GroupColor, TabId, Tabs};
use gpui::{Context, Pixels, Point, Window, WindowHandle};

use super::{
    Axis, BrowserWindow, carry,
    maths::{self, Aim, Onto, Target},
};
use place::{group_into, place};

/// What a group made by letting one tab go over another is called, before it is renamed.
const NEW_GROUP: &str = "Group";

/// Where the pointer holds a window opened for tabs taken out of another window's strip.
const GRIP: (f32, f32) = (90., 22.);

/// The other window whose strip has the dragged tabs, and their ids there.
#[derive(Clone)]
pub(super) struct Visit {
    pub(super) window: WindowHandle<BrowserWindow>,
    pub(super) tabs: Vec<TabId>,
}

/// Where the dragged tabs were when the drag began, and the groups they were in, for Escape.
#[derive(Default)]
pub(super) struct Home {
    back: Option<DropAt>,
    groups: Vec<(TabId, Option<String>, GroupColor)>,
}

impl Home {
    pub(super) fn of(tabs: &Tabs, carried: &[TabId]) -> Self {
        Self {
            back: carry::place_of(&tabs.strip_order(), carried),
            groups: carried
                .iter()
                .filter_map(|id| tabs.iter().find(|tab| tab.id == *id))
                .map(|tab| (tab.id, tab.group.clone(), tab.group_color))
                .collect(),
        }
    }

    /// Puts the tabs back where they were, in the groups they were in.
    fn restore(&self, tabs: &mut Tabs, carried: &[TabId]) {
        if let Some(back) = self.back {
            tabs.move_tabs(carried, back);
        }
        for (id, group, color) in &self.groups {
            match group {
                Some(group) => {
                    tabs.group_tabs(&[*id], group, *color);
                }
                None => tabs.ungroup_tabs(&[*id]),
            }
        }
    }
}

impl BrowserWindow {
    /// Called on every move of a drag, after `aim_drop` and `aim_remote`: the carried tabs land where
    /// the pointer (`pointer`, in this window) is.
    pub(in crate::window::tab_drag) fn land_live(
        &mut self,
        pointer: Point<Pixels>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let Some(drag) = self.tab_drag.active.as_ref() else {
            return;
        };
        if drag.pending || drag.consumed || !maths::is_drag(drag.started, pointer) {
            return;
        }
        if let Some(visit) = drag.visit.clone() {
            self.visit_moved(visit, pointer, window, cx);
        } else if self.carries() {
            self.carried_moved(window, cx);
        } else if !drag.away {
            self.place_here(pointer, cx);
        } else if let Some(over) = drag.over {
            let carried = drag.carried.clone();
            if self.can_go_live(&carried) {
                self.visit_from_here(over, carried, window, cx);
            }
        }
    }

    /// Where the middle of the dragged tab is when the pointer is at `pointer`.
    fn dragged_middle(&self, pointer: Point<Pixels>) -> Point<Pixels> {
        let offset = self
            .tab_drag
            .active
            .as_ref()
            .map_or(Point::default(), |drag| drag.middle);
        pointer + offset
    }

    /// Whether the tabs may move into another window as they are dragged: not from a private window,
    /// and none of them one an agent works in.
    fn can_go_live(&self, tabs: &[TabId]) -> bool {
        !self.kind.is_private()
            && !tabs
                .iter()
                .any(|id| self.background_run_owns(*id) || self.foreground_run_owns(*id))
    }

    /// The tabs in this window's strip: they take the place the dragged tab's middle is over, or stay
    /// while it is over something to group with, which is ringed.
    fn place_here(&mut self, pointer: Point<Pixels>, cx: &mut Context<Self>) {
        let Some(drag) = self.tab_drag.active.as_ref() else {
            return;
        };
        let carried = drag.carried.clone();
        let aim = self.aim_here(&carried, self.dragged_middle(pointer));
        let changed = place(&mut self.tabs, &carried, &aim);
        if changed || self.tab_drag.onto_mark != aim.onto {
            self.tab_drag.onto_mark = aim.onto;
            cx.notify();
        }
    }

    /// Where tabs whose middle is at `middle` are aimed in this window's strip; `carried` are the
    /// dragged tabs already in it.
    fn aim_here(&self, carried: &[TabId], middle: Point<Pixels>) -> Aim {
        let placed = self.tab_drag.rects.placed();
        let mut aim = maths::aim(&placed, &self.grouping_targets(carried), carried, middle);
        aim.at = aim.at.map(|at| self.tabs.outside_split(at));
        aim
    }

    /// What tabs dragged in this window's strip could be grouped with: each tab with no group, and
    /// each group none of them is in, from its head to its last tab. Pinned tabs take no group, and
    /// the group the tabs are in takes no group inside it.
    fn grouping_targets(&self, carried: &[TabId]) -> Vec<Target> {
        let rects = &self.tab_drag.rects;
        let placed = rects.placed();
        let heads = rects.group_heads();
        let tab = |id: TabId| self.tabs.iter().find(|tab| tab.id == id);
        let mut targets: Vec<Target> = placed
            .iter()
            .filter(|place| !carried.contains(&place.id))
            .filter(|place| tab(place.id).is_some_and(|tab| !tab.pinned && tab.group.is_none()))
            .map(|place| Target {
                onto: Onto::Tab(place.id),
                bounds: place.bounds,
                axis: place.axis,
                ends: None,
            })
            .collect();
        let order = self.tabs.strip_order();
        let mut names: Vec<String> = Vec::new();
        for name in order
            .iter()
            .filter_map(|id| tab(*id).and_then(|tab| tab.group.clone()))
        {
            if !names.contains(&name) {
                names.push(name);
            }
        }
        for name in names {
            let members: Vec<TabId> = order
                .iter()
                .copied()
                .filter(|id| tab(*id).is_some_and(|tab| tab.group.as_deref() == Some(&name)))
                .collect();
            if carried.iter().any(|id| members.contains(id)) {
                continue;
            }
            let mut axis = None;
            let mut bounds = heads
                .iter()
                .filter(|head| head.name == name)
                .map(|head| head.bounds)
                .reduce(|a, b| a.union(&b));
            for place in placed.iter().filter(|place| members.contains(&place.id)) {
                bounds = Some(bounds.map_or(place.bounds, |bounds| bounds.union(&place.bounds)));
                axis = Some(place.axis);
            }
            let Some(bounds) = bounds else {
                continue;
            };
            let axis = axis.unwrap_or(if rects.across.get() {
                Axis::Across
            } else {
                Axis::Down
            });
            targets.push(Target {
                onto: Onto::Group(name),
                bounds,
                axis,
                ends: members.first().copied().zip(members.last().copied()),
            });
        }
        targets
    }

    /// Where tabs that visit this window's strip are aimed when the pointer is at `local` in this
    /// window's measure and the dragged tab's middle at `middle`, while the pointer is still within
    /// the strip's reach (wider than the reach a tab comes into it from: `maths::over_strip`, which
    /// `strip_under` asks, so that a tab at the edge does not go back and forth). `carried` are the
    /// dragged tabs in it.
    fn live_aim(
        &self,
        local: Point<Pixels>,
        middle: Point<Pixels>,
        carried: &[TabId],
    ) -> Option<Aim> {
        let rects = &self.tab_drag.rects;
        let strip = rects.strip.get()?;
        maths::in_reach(strip, local, rects.across.get()).then(|| self.aim_here(carried, middle))
    }

    /// The place tabs coming into this window's strip from elsewhere first take: by the dragged tab's
    /// middle, before or after the nearest tab, whatever they could be grouped with there.
    fn entry_place(&self, middle: Point<Pixels>) -> Option<DropAt> {
        maths::slot(&self.tab_drag.rects.placed(), &[], middle)
            .map(|at| self.tabs.outside_split(at))
    }

    /// The release of a drag in this window's strip, the dragged tab's middle at `middle`: let go
    /// over a tab with no group, the tabs make a group with it; over a group they are not in, they go
    /// into it.
    pub(in crate::window::tab_drag) fn end_here(
        &mut self,
        carried: &[TabId],
        middle: Point<Pixels>,
        cx: &mut Context<Self>,
    ) {
        let aim = self.aim_here(carried, middle);
        if let Some(onto) = &aim.onto
            && group_into(&mut self.tabs, carried, onto)
        {
            cx.notify();
        }
        self.tab_drag.onto_mark = None;
    }
}
