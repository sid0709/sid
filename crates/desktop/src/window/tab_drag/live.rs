//! Dragged tabs land as the pointer goes, as Chrome's do, and there is no line of where a release
//! would put them: the tabs are there already.
//!
//! Along a strip they take the place they are over at once (`place.rs`): between two tabs of a
//! group they are in it, anywhere else out of their group. Over the middle of a tab of a group, or
//! over a group's head (the sidebar's folder, the strip's label), they go into that group; held over
//! the middle of a tab with no group for `GROUP_DWELL`, or let go there, they make a group with it.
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

use std::time::Instant;

use browser_core::{DropAt, GroupColor, TabId, Tabs};
use gpui::{Context, Pixels, Point, Window, WindowHandle, WindowId};

use super::{
    BrowserWindow, carry,
    maths::{self, Aim, GROUP_DWELL, Onto},
};
use place::{mark_of, place};

/// What a group made by holding one tab over another is called, before it is renamed.
const NEW_GROUP: &str = "Group";

/// Where the pointer holds a window opened for tabs taken out of another window's strip.
const GRIP: (f32, f32) = (90., 22.);

/// The other window whose strip has the dragged tabs, and their ids there.
#[derive(Clone)]
pub(super) struct Visit {
    pub(super) window: WindowHandle<BrowserWindow>,
    pub(super) tabs: Vec<TabId>,
}

/// What the dragged tabs are held over, in which window, since when, and whether holding them has
/// made a group already.
pub(super) struct Dwell {
    onto: Onto,
    window: WindowId,
    since: Instant,
    fired: bool,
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

/// How near a strip the pointer must be to count as over it: closer to come into it from elsewhere
/// than to stay in it once there, so that a tab at the edge does not go back and forth.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Reach {
    Enter,
    Stay,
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
            self.place_here(pointer, window, cx);
        } else if let Some(over) = drag.over {
            let carried = drag.carried.clone();
            if self.can_go_live(&carried) {
                self.visit_from_here(over, carried, window, cx);
            }
        }
    }

    /// While the tabs are held still over a tab with no group: once they have been held there long
    /// enough, the group is made. From the drag's steady tick.
    pub(in crate::window::tab_drag) fn dwell_tick(
        &mut self,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let due = self.tab_drag.active.as_ref().is_some_and(|drag| {
            drag.dwell.as_ref().is_some_and(|dwell| {
                !dwell.fired
                    && matches!(dwell.onto, Onto::Tab(_))
                    && dwell.since.elapsed() >= GROUP_DWELL
            })
        });
        if due {
            self.land_live(window.mouse_position(), window, cx);
        }
    }

    /// Notes what the tabs are held over now, in the window `window`. Returns whether they have been
    /// held over the same thing for `GROUP_DWELL`.
    fn held(&mut self, onto: Option<&Onto>, window: WindowId) -> bool {
        let Some(drag) = self.tab_drag.active.as_mut() else {
            return false;
        };
        match (onto, drag.dwell.as_mut()) {
            (Some(onto), Some(dwell)) if dwell.onto == *onto && dwell.window == window => {
                let ready = dwell.since.elapsed() >= GROUP_DWELL;
                dwell.fired |= ready;
                ready
            }
            (Some(onto), _) => {
                drag.dwell = Some(Dwell {
                    onto: onto.clone(),
                    window,
                    since: Instant::now(),
                    fired: false,
                });
                false
            }
            (None, _) => {
                drag.dwell = None;
                false
            }
        }
    }

    /// Whether the tabs may move into another window as they are dragged: not from a private window,
    /// and none of them one an agent works in.
    fn can_go_live(&self, tabs: &[TabId]) -> bool {
        !self.kind.is_private()
            && !tabs
                .iter()
                .any(|id| self.background_run_owns(*id) || self.foreground_run_owns(*id))
    }

    /// The tabs in this window's strip: they take the place, or the group, the pointer is over.
    fn place_here(&mut self, pointer: Point<Pixels>, window: &Window, cx: &mut Context<Self>) {
        let Some(drag) = self.tab_drag.active.as_ref() else {
            return;
        };
        let carried = drag.carried.clone();
        let rects = &self.tab_drag.rects;
        let aim = maths::aim(&rects.placed(), &rects.group_heads(), &carried, pointer);
        let ready = self.held(aim.onto.as_ref(), window.window_handle().window_id());
        let mark = mark_of(&self.tabs, &aim, ready);
        let changed = place(&mut self.tabs, &carried, &aim, ready);
        if changed || self.tab_drag.onto_mark != mark {
            self.tab_drag.onto_mark = mark;
            cx.notify();
        }
    }

    /// Where tabs at `local` in this window's measure are aimed in its strip, when the pointer is
    /// near enough to it (`reach`). `carried` are the dragged tabs already in it.
    fn live_aim(&self, local: Point<Pixels>, carried: &[TabId], reach: Reach) -> Option<Aim> {
        let rects = &self.tab_drag.rects;
        let strip = rects.strip.get()?;
        let near = match reach {
            Reach::Enter => maths::over_strip(strip, local),
            Reach::Stay => maths::in_reach(strip, local, rects.across.get()),
        };
        if !near {
            return None;
        }
        let mut aim = maths::aim(&rects.placed(), &rects.group_heads(), carried, local);
        aim.at = aim.at.map(|at| self.tabs.outside_split(at));
        Some(aim)
    }

    /// The release of a drag in this window's strip: a tab let go over the middle of a tab with no
    /// group makes a group with it.
    pub(in crate::window::tab_drag) fn end_here(
        &mut self,
        carried: &[TabId],
        pointer: Point<Pixels>,
        cx: &mut Context<Self>,
    ) {
        let rects = &self.tab_drag.rects;
        let aim = maths::aim(&rects.placed(), &rects.group_heads(), carried, pointer);
        if matches!(aim.onto, Some(Onto::Tab(_))) && place(&mut self.tabs, carried, &aim, true) {
            cx.notify();
        }
        self.tab_drag.onto_mark = None;
    }
}
