//! What dragged tabs do in a strip: they take the place they are aimed at as they go, and, let go
//! over something to group with, make a group with a tab or go into a group. Plain tabs in, plain
//! answers out.

use browser_core::{DropAt, TabId, Tabs};

use super::{Aim, NEW_GROUP, Onto};
use crate::locale::t;

/// The order of the strip and the group of each of its tabs, to tell whether placing changed them.
fn shape(tabs: &Tabs) -> Vec<(TabId, Option<String>)> {
    tabs.strip_order()
        .into_iter()
        .map(|id| {
            let group = tabs
                .iter()
                .find(|tab| tab.id == id)
                .and_then(|tab| tab.group.clone());
            (id, group)
        })
        .collect()
}

/// Moves the dragged tabs `ids` to the place `aim` names, as they are dragged. Over something to
/// group with they stay where they are: the grouping is the release's. A tab that moves beside a tab
/// of its own group stays in that group, at its end or start too, so tabs trade places inside a
/// group; beside any other tab it leaves its group. Returns whether the strip changed.
pub(super) fn place(tabs: &mut Tabs, ids: &[TabId], aim: &Aim) -> bool {
    let Some(at) = aim.at.filter(|_| aim.onto.is_none()) else {
        return false;
    };
    let before = shape(tabs);
    let group_of = |tabs: &Tabs, id: TabId| {
        tabs.iter()
            .find(|tab| tab.id == id && !tab.pinned)
            .and_then(|tab| tab.group.clone().map(|group| (group, tab.group_color)))
    };
    let was: Vec<(TabId, String)> = ids
        .iter()
        .filter_map(|id| group_of(tabs, *id).map(|(group, _)| (*id, group)))
        .collect();
    let anchor = group_of(tabs, at.tab());
    let moved = tabs.move_tabs(ids, at);
    if let Some((group, color)) = &anchor {
        let stay: Vec<TabId> = was
            .iter()
            .filter(|(_, was_in)| was_in == group)
            .map(|(id, _)| *id)
            .collect();
        if !stay.is_empty() {
            tabs.group_tabs(&stay, group, *color);
        }
    }
    // Where the tabs did not move, the place still says which side of a group's edge they are on:
    // named by a tab outside their group, they leave it, unless they are inside a run of it.
    if !moved {
        let anchor = anchor.map(|(group, _)| group);
        for (id, group) in &was {
            if anchor.as_ref() != Some(group) && !inside_run(tabs, *id, group) {
                tabs.ungroup_tabs(&[*id]);
            }
        }
    }
    shape(tabs) != before
}

/// Whether the tabs on both sides of the tab `id` in the strip are in the group `group`.
fn inside_run(tabs: &Tabs, id: TabId, group: &str) -> bool {
    let order = tabs.strip_order();
    let Some(at) = order.iter().position(|other| *other == id) else {
        return false;
    };
    let in_group = |index: Option<usize>| {
        index
            .and_then(|index| order.get(index))
            .is_some_and(|other| {
                tabs.iter()
                    .any(|tab| tab.id == *other && tab.group.as_deref() == Some(group))
            })
    };
    in_group(at.checked_sub(1)) && in_group(Some(at + 1))
}

/// The dragged tabs let go over `onto`: with a tab that has no group they make a new group, after
/// it; into a group they are not in they go, at its end. Returns whether the strip changed.
pub(super) fn group_into(tabs: &mut Tabs, ids: &[TabId], onto: &Onto) -> bool {
    let before = shape(tabs);
    match onto {
        Onto::Tab(target) => {
            let alone = tabs
                .iter()
                .any(|tab| tab.id == *target && !tab.pinned && tab.group.is_none());
            if alone && !ids.contains(target) {
                tabs.move_tabs(ids, DropAt::After(*target));
                let title = tabs.unique_group_title(t(NEW_GROUP));
                let color = tabs.fresh_group_color();
                let members: Vec<TabId> = std::iter::once(*target)
                    .chain(ids.iter().copied())
                    .collect();
                tabs.group_tabs(&members, &title, color);
            }
        }
        Onto::Group(name) if takes(tabs, ids, name) => join_at_end(tabs, ids, name),
        Onto::Group(_) => {}
    }
    shape(tabs) != before
}

/// Whether the group `name` takes any of the dragged tabs: one that is not pinned and not in it yet.
fn takes(tabs: &Tabs, ids: &[TabId], name: &str) -> bool {
    ids.iter().any(|id| {
        tabs.iter()
            .any(|tab| tab.id == *id && !tab.pinned && tab.group.as_deref() != Some(name))
    })
}

/// The dragged tabs into the group `name`, after its last tab; a folded group opens for them.
fn join_at_end(tabs: &mut Tabs, ids: &[TabId], name: &str) {
    let Some(color) = tabs.group_color(name) else {
        return;
    };
    if tabs.group_collapsed(name) {
        tabs.toggle_group(name);
    }
    let last = tabs
        .strip_order()
        .into_iter()
        .rev()
        .filter(|id| !ids.contains(id))
        .find(|id| {
            tabs.iter()
                .any(|tab| tab.id == *id && tab.group.as_deref() == Some(name))
        });
    if let Some(last) = last {
        tabs.move_tabs(ids, DropAt::After(last));
    }
    tabs.group_tabs(ids, name, color);
}
