use browser_core::{GroupColor, TabId, Tabs, web_address};
use serde_json::json;
use sid_harness::{
    action::Kind,
    observe::{TabInfo, TabState},
};

use super::{Engine, Event, PageReply, Run, Sender};

struct RunTab {
    id: TabId,
    number: u32,
    from: Option<u32>,
    /// Input has gone to this tab, so it may hold content that is not saved yet.
    written: bool,
    /// A tab of the person's that the run went to: it is never closed by the run.
    adopted: bool,
}

/// The tab group a run's tabs are in while it works, as Claude for Chrome shows its own.
const GROUP: &str = "Sid";
/// The most of the person's other tabs a run is told of at each look.
const OTHER_TABS: usize = 40;

pub(super) struct RunTabs {
    entries: Vec<RunTab>,
    next: u32,
    /// The run is told of its own tabs alone: the others are for whoever gave it its part of the task.
    alone: bool,
    /// The window's other tabs, numbered as the run was told of them, which it may go to.
    others: Vec<(TabId, u32)>,
    /// The group the run's tabs are in, and the group each of them was in before.
    group: Option<String>,
    before: Vec<(TabId, Option<(String, GroupColor)>)>,
}

impl RunTabs {
    pub(super) fn new(root: TabId) -> Self {
        Self {
            entries: vec![RunTab {
                id: root,
                number: 1,
                from: None,
                written: false,
                adopted: false,
            }],
            next: 2,
            alone: false,
            others: Vec::new(),
            group: None,
            before: Vec::new(),
        }
    }

    /// The tabs of a part of a task, which has only its own: two parts never work in one tab, nor in the person's.
    pub(super) fn of_part(root: TabId) -> Self {
        Self {
            alone: true,
            ..Self::new(root)
        }
    }

    pub(super) fn ids(&self) -> impl Iterator<Item = TabId> + '_ {
        self.entries.iter().map(|entry| entry.id)
    }

    pub(super) fn contains(&self, id: TabId) -> bool {
        self.entries.iter().any(|entry| entry.id == id)
    }

    /// The run's tabs, and the person's others. `taken` are at work on parts of the task: those are neither.
    pub(super) fn list(&mut self, tabs: &Tabs, current: TabId, taken: &[TabId]) -> Vec<TabInfo> {
        let mut list = self.own_list(tabs, current);
        if self.alone {
            return list;
        }
        // The person's other tabs in the window, which the run may read and go to: as many as a
        // look can carry.
        let others: Vec<TabId> = tabs
            .visible()
            .map(|tab| tab.id)
            .filter(|id| !self.contains(*id) && !taken.contains(id))
            .take(OTHER_TABS)
            .collect();
        self.others.retain(|(id, _)| others.contains(id));
        for id in others {
            let number = match self.others.iter().find(|(other, _)| *other == id) {
                Some((_, number)) => *number,
                None => {
                    let number = self.next;
                    self.next += 1;
                    self.others.push((id, number));
                    number
                }
            };
            let Some(page) = tabs.iter().find(|tab| tab.id == id) else {
                continue;
            };
            list.push(TabInfo {
                number,
                from: None,
                title: page.label().to_owned(),
                url: page.address.clone(),
                state: if page.navigation.loading {
                    TabState::Loading
                } else {
                    TabState::Left
                },
            });
        }
        list
    }

    fn own_list(&self, tabs: &Tabs, current: TabId) -> Vec<TabInfo> {
        let from = self
            .entries
            .iter()
            .find(|entry| entry.id == current)
            .and_then(|entry| entry.from);
        self.entries
            .iter()
            .filter_map(|entry| {
                let page = tabs.iter().find(|tab| tab.id == entry.id)?;
                Some(TabInfo {
                    number: entry.number,
                    from: entry.from,
                    title: page.label().to_owned(),
                    url: page.address.clone(),
                    state: if entry.id == current {
                        TabState::Here
                    } else if page.navigation.loading {
                        TabState::Loading
                    } else if Some(entry.number) == from {
                        TabState::Waiting
                    } else {
                        TabState::Left
                    },
                })
            })
            .collect()
    }

    fn open(&mut self, tabs: &mut Tabs, current: TabId, address: &str, background: bool) -> TabId {
        // Where the person is not, a tab opens behind the one they look at.
        let here = tabs.visible().any(|tab| tab.id == current);
        let id = if background || !here {
            tabs.open_behind(current, address.to_owned())
        } else {
            let container = tabs
                .iter()
                .find(|tab| tab.id == current)
                .and_then(|tab| tab.container.clone());
            tabs.keep_selection(|tabs| {
                let id = tabs.open_after(current, address.to_owned());
                if container.is_some() {
                    tabs.set_container(id, container);
                }
                id
            })
        };
        self.add(current, id);
        id
    }

    /// A tab opened from the one the run is in is the run's too.
    fn add(&mut self, from: TabId, id: TabId) {
        let from = self.entries.iter().find(|entry| entry.id == from);
        self.entries.push(RunTab {
            id,
            number: self.next,
            from: from.map(|entry| entry.number),
            written: false,
            adopted: false,
        });
        self.next += 1;
    }

    /// Takes out a tab that is gone, and says which one it came from. None for the first, and for one that is not the run's.
    fn forget(&mut self, id: TabId) -> Option<TabId> {
        let at = self.entries.iter().position(|entry| entry.id == id)?;
        if at == 0 {
            return None;
        }
        let from = self.entries.remove(at).from;
        let from = from.and_then(|from| self.entries.iter().find(|entry| entry.number == from));
        Some(from.map_or(self.root(), |entry| entry.id))
    }

    /// Notes that input went to a tab of the run, so that it is kept when the run ends.
    pub(super) fn mark_written(&mut self, id: TabId) {
        if let Some(entry) = self.entries.iter_mut().find(|entry| entry.id == id) {
            entry.written = true;
        }
    }

    /// Takes out the tabs the run opened and never sent input to, and returns them to close. The
    /// original tab is the person's, and a tab with input in it stays open for the person to check.
    pub(super) fn drain_temporary(&mut self) -> Vec<TabId> {
        let mut closing = Vec::new();
        let mut index = 0;
        self.entries.retain(|entry| {
            let keep = index == 0 || entry.written;
            index += 1;
            if !keep {
                closing.push(entry.id);
            }
            keep
        });
        closing
    }

    /// Takes out the tabs of a part that is over, and returns the ones to close: all of them, but for the ones in `stay`
    /// and, when `typed` stays too, those that input went to.
    pub(super) fn drain_part(&mut self, stay: &[TabId], typed: bool) -> Vec<TabId> {
        let mut closing = Vec::new();
        self.entries.retain(|entry| {
            let keep = entry.adopted || stay.contains(&entry.id) || (typed && entry.written);
            if !keep {
                closing.push(entry.id);
            }
            keep
        });
        closing
    }

    pub(super) fn root(&self) -> TabId {
        self.entries[0].id
    }

    fn resolve(&self, number: u32) -> Option<TabId> {
        self.entries
            .iter()
            .find(|entry| entry.number == number)
            .map(|entry| entry.id)
            .or_else(|| {
                self.others
                    .iter()
                    .find(|(_, other)| *other == number)
                    .map(|(id, _)| *id)
            })
    }

    /// A tab of the person's that the run goes to becomes one of the run's, under the number it
    /// was listed with, and joins the run's group. It is never closed by the run.
    fn adopt(&mut self, tabs: &mut Tabs, id: TabId) {
        if self.contains(id) {
            return;
        }
        let number = match self.others.iter().position(|(other, _)| *other == id) {
            Some(at) => self.others.remove(at).1,
            None => {
                self.next += 1;
                self.next - 1
            }
        };
        self.entries.push(RunTab {
            id,
            number,
            from: None,
            written: true,
            adopted: true,
        });
        self.join_group(tabs, id);
    }

    /// Puts the run's first tab in a tab group of its own, which the tabs it opens and goes to
    /// join while it works.
    pub(super) fn start_group(&mut self, tabs: &mut Tabs) {
        if self.group.is_some() {
            return;
        }
        self.group = Some(tabs.unique_group_title(GROUP));
        self.join_group(tabs, self.root());
    }

    pub(super) fn join_group(&mut self, tabs: &mut Tabs, id: TabId) {
        let Some(group) = self.group.clone() else {
            return;
        };
        let Some(tab) = tabs.iter().find(|tab| tab.id == id) else {
            return;
        };
        if tab.pinned || tab.group.as_deref() == Some(group.as_str()) {
            return;
        }
        let before = tab.group.clone().map(|name| (name, tab.group_color));
        self.before.push((id, before));
        let color = tabs
            .group_color(&group)
            .unwrap_or_else(|| tabs.fresh_group_color());
        tabs.group_tabs(&[id], &group, color);
    }

    /// The run is over: its tabs leave its group, each back to the group it was in before.
    pub(super) fn release_group(&mut self, tabs: &mut Tabs) {
        let Some(group) = self.group.take() else {
            return;
        };
        let members: Vec<TabId> = tabs
            .iter()
            .filter(|tab| tab.group.as_deref() == Some(group.as_str()))
            .map(|tab| tab.id)
            .collect();
        for id in members {
            match self
                .before
                .iter()
                .find(|(tab, _)| *tab == id)
                .and_then(|(_, before)| before.clone())
            {
                Some((name, color)) => {
                    tabs.group_tabs(&[id], &name, color);
                }
                None => tabs.ungroup_tabs(&[id]),
            }
        }
        self.before.clear();
    }

    fn leave(
        &mut self,
        tabs: &mut Tabs,
        current: TabId,
        number: Option<u32>,
        close: bool,
    ) -> Result<(TabId, TabId), String> {
        let Some(at) = self
            .entries
            .iter()
            .position(|entry| number.map_or(entry.id == current, |number| entry.number == number))
        else {
            return Err("That tab is no longer part of this run.".into());
        };
        let entry = &self.entries[at];
        if at == 0 || (close && entry.adopted) {
            return Err("The original tab belongs to the user. Leave it open and use a tab opened by this run for this action.".into());
        }
        let id = entry.id;
        let next = if id == current {
            let parent = entry.from.and_then(|number| self.resolve(number));
            parent
                .into_iter()
                .chain(self.entries.iter().map(|entry| entry.id))
                .find(|&candidate| candidate != id && tabs.activate_any(candidate))
                .ok_or_else(|| "There is no other tab in this run to return to.".to_owned())?
        } else {
            current
        };
        if close {
            // Run-created research tabs are temporary and do not enter recently closed history.
            tabs.detach(id);
        }
        let left = self.entries.remove(at);
        // A tab of the person's that the run leaves is theirs again, under the same number.
        if left.adopted {
            self.others.push((left.id, left.number));
        }
        Ok((id, next))
    }
}

impl Run {
    /// The window the run's page opened is in the tab `popup` now: the run goes on there.
    pub(crate) fn goes_to_window(&mut self, popup: TabId, tabs: &mut Tabs) {
        let Some(set) = &mut self.tab_set else {
            return;
        };
        set.add(self.tab, popup);
        set.join_group(tabs, popup);
        self.switch_page(popup);
    }

    /// A page of the run's closed itself, as a sign-in's window does once it is done: the run that was in it is back in the
    /// tab it came from. The run's first tab is no such page: with it the run is over.
    pub(crate) fn leaves_closed(&mut self, closed: TabId, tabs: &mut Tabs) {
        let Some(set) = &mut self.tab_set else {
            return;
        };
        let Some(back) = set.forget(closed) else {
            return;
        };
        if self.tab == closed {
            if !self.in_background {
                tabs.activate_any(back);
            }
            self.switch_page(back);
        }
    }

    fn switch_page(&mut self, tab: TabId) {
        self.tab = tab;
        self.cursor_world = None;
        self.pressed_mouse = None;
        self.last_input = None;
        self.load_failure = None;
        self.navigating = false;
    }

    pub(super) fn tab_action(
        &mut self,
        kind: Kind,
        reply: Sender<PageReply>,
        engine: &mut Engine,
        tabs: &mut Tabs,
    ) -> Option<Event> {
        let previous = self.tab;
        // Out of sight, the run moves among its own tabs without bringing one to the front.
        let front = self
            .in_background
            .then(|| tabs.active().map(|tab| tab.id))
            .flatten();
        let result = self.change_run_tabs(kind, engine, tabs);
        if let Some(front) = front
            && tabs.active().is_none_or(|tab| tab.id != front)
        {
            tabs.activate_any(front);
        }
        match result {
            Ok((tab, event)) => {
                if tab != previous {
                    self.switch_page(tab);
                }
                let _ = reply.send(Ok(json!({"switched": tab != previous})));
                event
            }
            Err(error) => {
                let _ = reply.send(Err(error));
                None
            }
        }
    }

    fn change_run_tabs(
        &mut self,
        kind: Kind,
        engine: &mut Engine,
        tabs: &mut Tabs,
    ) -> Result<(TabId, Option<Event>), String> {
        let set = self
            .tab_set
            .as_mut()
            .ok_or_else(|| "Tab actions are unavailable in this run.".to_owned())?;
        let current = self.tab;
        match kind {
            Kind::NewTab { url, background } => {
                let address = web_address(&url)
                    .filter(|address| address != browser_core::NEW_TAB)
                    .ok_or_else(|| "Sid can open tabs at HTTP and HTTPS addresses.".to_owned())?;
                let tab = set.open(tabs, current, &address, background);
                if let Some(container) = tabs
                    .iter()
                    .find(|page| page.id == tab)
                    .and_then(|page| page.container.as_deref())
                {
                    engine.set_container(tab, Some(container));
                }
                Ok(if background {
                    (current, Some(Event::TabPreload(tab, address)))
                } else {
                    (tab, Some(Event::TabChanged))
                })
            }
            Kind::SwitchTab { tab } => {
                let id = set
                    .resolve(tab)
                    .filter(|&id| tabs.activate_any(id))
                    .ok_or_else(|| "That tab is no longer open.".to_owned())?;
                // A tab of the person's becomes one of the run's.
                set.adopt(tabs, id);
                Ok((id, (id != current).then_some(Event::TabChanged)))
            }
            Kind::CloseTab { tab } => {
                let (closed, next) = set.leave(tabs, current, tab, true)?;
                engine.close(closed);
                Ok((next, Some(Event::TabChanged)))
            }
            Kind::ParkTab { tab } => {
                let (_, next) = set.leave(tabs, current, Some(tab), false)?;
                Ok((next, (next != current).then_some(Event::TabChanged)))
            }
            _ => Err("That is not a tab action.".into()),
        }
    }
}

#[cfg(test)]
mod tests;
