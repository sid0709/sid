//! Where dragged tabs go in a strip: the place they are over, the group whose tab or head they are
//! over, or a new group with the tab they are held over. Plain tabs in, plain answers out.

use browser_core::{DropAt, GroupColor, TabId, Tabs};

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

/// The group of the tab `id`, with its colour, unless the tab is pinned or gone (`Err`).
fn group_of(tabs: &Tabs, id: TabId) -> Result<Option<(String, GroupColor)>, ()> {
    let tab = tabs
        .iter()
        .find(|tab| tab.id == id && !tab.pinned)
        .ok_or(())?;
    Ok(tab.group.clone().map(|group| (group, tab.group_color)))
}

/// Puts the dragged tabs `ids` where `aim` says in `tabs`: into the group whose head or tab they are
/// over, at the place they are over, or, over a tab with no group, into a new group with it once
/// they have been held there (`ready`). Returns whether the strip changed.
pub(super) fn place(tabs: &mut Tabs, ids: &[TabId], aim: &Aim, ready: bool) -> bool {
    let before = shape(tabs);
    match &aim.onto {
        // Tabs of the group over its own head are on their way out of it, and pinned tabs stay
        // out of groups: neither moves for a head.
        Some(Onto::Group(name)) if !takes(tabs, ids, name) => {}
        Some(Onto::Group(name)) => join_at_end(tabs, ids, name),
        Some(Onto::Tab(target)) => match group_of(tabs, *target) {
            Ok(Some((group, color))) => {
                tabs.move_tabs(ids, DropAt::After(*target));
                tabs.group_tabs(ids, &group, color);
            }
            Ok(None) if ready => {
                tabs.move_tabs(ids, DropAt::After(*target));
                let title = tabs.unique_group_title(t(NEW_GROUP));
                let color = tabs.fresh_group_color();
                let members: Vec<TabId> = std::iter::once(*target)
                    .chain(ids.iter().copied())
                    .collect();
                tabs.group_tabs(&members, &title, color);
            }
            Ok(None) => {}
            // Over a pinned tab the tabs only move.
            Err(()) => {
                if let Some(at) = aim.at {
                    tabs.move_tabs(ids, at);
                }
            }
        },
        None => {
            if let Some(at) = aim.at {
                tabs.move_tabs(ids, at);
            }
        }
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

/// The tab to mark as the one a group would be made with: the tab with no group the dragged tabs
/// are over, until holding them there has made the group.
pub(super) fn mark_of(tabs: &Tabs, aim: &Aim, ready: bool) -> Option<TabId> {
    match &aim.onto {
        Some(Onto::Tab(target)) if !ready && matches!(group_of(tabs, *target), Ok(None)) => {
            Some(*target)
        }
        _ => None,
    }
}
