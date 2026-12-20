//! Dragging tabs, in the strip across the top and in the sidebar.
//!
//! The strips draw the tabs and tell the window where each one went ([`TabRects`]). A press on a
//! tab picks it (see `tab_actions.rs`), and the pointer moving on with the button down makes a drag
//! of the tab, or of all the picked tabs when the tab is one of them. The tabs land as the pointer
//! goes (`live.rs`): along a strip they take the place they are over, go into a group whose tab or
//! head they are over, or make a group with a tab they are held over; out of every strip they are
//! carried in a window that follows the pointer (`carry.rs`); over the strip of another window, or
//! back over this one's, they are in that strip at once. Escape puts them back where they were.

mod actions;
mod aim;
mod carry;
mod finish;
mod live;
pub(crate) mod maths;
mod rects;
mod split;
#[cfg(test)]
mod tests;

use std::{cell::Cell, cell::RefCell, rc::Rc, time::Duration};

use browser_core::{DropAt, TabId};
use gpui::{
    AnyElement, Bounds, Canvas, Context, DragMoveEvent, IntoElement as _, Pixels, Point,
    ScrollHandle, Styled as _, Timer, Window, WindowHandle, canvas, point, px,
};

pub(crate) use maths::Axis;
use maths::{Placed, PlacedGroup};

use super::{BrowserWindow, screen};
use crate::chrome::tabs::{DraggedTab, DraggingTab};

#[cfg(test)]
use self::aim::scroll_down_by;
use self::finish::forget_remote;
pub(super) use self::finish::new_window_origin;
pub(crate) use self::rects::TabRects;
use super::drag;

/// How often a strip scrolls while a tab is held at its end.
const TICK: Duration = Duration::from_millis(16);

/// Which edge of a tab the line that shows where a drop lands is drawn on.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Edge {
    Before,
    After,
}

/// What a tab is drawn with beyond itself: whether it is picked, whether it is being carried, the
/// line of the drop that lands on it, whether dragged tabs are held over it to make a group with
/// it, and where it tells the window it was drawn.
#[derive(Clone)]
pub(crate) struct Look {
    pub picked: bool,
    pub carried: bool,
    pub edge: Option<Edge>,
    pub onto: bool,
    pub rects: TabRects,
    pub axis: Axis,
}

/// A press on a tab, until the button is let go: a click, or the start of a drag.
struct Press {
    tab: TabId,
    at: Point<Pixels>,
    /// The press was on a tab that is one of several picked, which a click on it ends.
    in_selection: bool,
}

/// The drag that is going on.
struct Active {
    grab: TabId,
    carried: Vec<TabId>,
    started: Point<Pixels>,
    in_selection: bool,
    /// Where a release would put the carried tabs, when the pointer is near the strip.
    drop: Option<DropAt>,
    /// The pointer is too far from the strip: a release takes the tabs out of it.
    away: bool,
    /// The pointer is away and over an edge of the page: a release splits the window, the dragged
    /// tab taking that side.
    split: Option<maths::SplitSide>,
    /// Something else took the drop (a workspace's button), which is all that happens.
    consumed: bool,
    ticking: bool,
    /// The other window whose strip shows where the tabs would land, while the pointer is over it.
    over: Option<WindowHandle<BrowserWindow>>,
    /// Where the grabbed tab is among the carried ones, which keep their order wherever they go.
    grab_index: usize,
    /// The other window whose strip has the carried tabs now, and their ids there (`live.rs`).
    visit: Option<live::Visit>,
    /// How far the middle of the grabbed tab is from the pointer, which the drag keeps: what the tabs
    /// are aimed at is told by that middle (`live.rs`).
    middle: Point<Pixels>,
    /// Where the tabs were and the groups they were in, for Escape.
    home: live::Home,
    /// A move of the tabs between windows is on its way, after the event at hand.
    pending: bool,
}

#[derive(Default)]
pub(crate) struct TabDrag {
    pub(crate) rects: TabRects,
    press: Option<Press>,
    active: Option<Active>,
    /// The tabs a folder of bookmarks is being named for, when it is for some and not for all.
    pub(crate) bookmark_only: Vec<TabId>,
    /// What scrolls the sidebar's list of tabs, and what scrolls the collapsed sidebar's.
    pub(crate) rail_scroll: ScrollHandle,
    pub(crate) collapsed_scroll: ScrollHandle,
    /// Where tabs dragged from another window would land in this one, while the pointer is over it.
    remote: Option<DropAt>,
    /// The window the dragged tabs are carried in once they are out of every strip.
    carry: carry::Carry,
    /// The tab that follows the pointer is not drawn: the window it is in goes with the pointer.
    pub(crate) hide_chip: Rc<Cell<bool>>,
    /// What the dragged tabs would be grouped with if let go now, which is ringed.
    pub(crate) onto_mark: Option<maths::Onto>,
}

impl TabDrag {
    pub(crate) fn begin_frame(&self) {
        self.rects.begin_frame();
    }

    /// A drag of tabs that began in this window goes on.
    pub(crate) fn drags(&self) -> bool {
        self.active.is_some()
    }
}
