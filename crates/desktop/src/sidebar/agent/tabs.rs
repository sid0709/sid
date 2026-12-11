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
            others: Vec::new(),
            group: None,
            before: Vec::new(),
        }
    }

    pub(super) fn contains(&self, id: TabId) -> bool {
        self.entries.iter().any(|entry| entry.id == id)
    }

    pub(super) fn list(&mut self, tabs: &Tabs, current: TabId) -> Vec<TabInfo> {
        let mut list = self.own_list(tabs, current);
        // The person's other tabs in the window, which the run may read and go to: as many as a
        // look can carry.
        let others: Vec<TabId> = tabs
            .visible()
            .map(|tab| tab.id)
            .filter(|id| !self.contains(*id))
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
        let parent = self.entries.iter().find(|entry| entry.id == current);
        let container = tabs
            .iter()
            .find(|tab| tab.id == current)
            .and_then(|tab| tab.container.clone());
        let id = tabs.keep_selection(|tabs| {
            let id = tabs.open_after(current, address.to_owned());
            if background {
                tabs.activate(current);
            }
            id
        });
        if container.is_some() {
            tabs.set_container(id, container);
        }
        self.entries.push(RunTab {
            id,
            number: self.next,
            from: parent.map(|entry| entry.number),
            written: false,
            adopted: false,
        });
        self.next += 1;
        id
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

    fn join_group(&mut self, tabs: &mut Tabs, id: TabId) {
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
mod tests {
    use super::*;

    #[test]
    fn research_tabs_return_to_the_original_page_without_touching_unrelated_tabs() {
        let mut tabs = Tabs::default();
        let unrelated = tabs.open("https://unrelated.example/".into());
        let root = tabs.open("https://workspace.example/draft".into());
        let mut run = RunTabs::new(root);

        let research = run.open(&mut tabs, root, "https://source.example/", false);
        assert_eq!(tabs.active().map(|tab| tab.id), Some(research));
        let views = run.list(&tabs, research);
        assert_eq!(views.len(), 3);
        assert_eq!(views[0].state, TabState::Waiting);
        assert_eq!(views[1].from, Some(1));
        // The person's other tab is listed too, after the run's, for the run to read or go to.
        assert_eq!(views[2].url, "https://unrelated.example/");
        assert_eq!(views[2].state, TabState::Left);
        assert_eq!(run.resolve(2), Some(research));
        assert!(run.leave(&mut tabs, research, Some(1), true).is_err());

        assert_eq!(
            run.leave(&mut tabs, research, None, true),
            Ok((research, root))
        );
        assert_eq!(tabs.active().map(|tab| tab.id), Some(root));
        assert_eq!(
            tabs.active().unwrap().address,
            "https://workspace.example/draft"
        );
        assert!(tabs.iter().any(|tab| tab.id == unrelated));
        assert!(!tabs.iter().any(|tab| tab.id == research));

        let background = run.open(&mut tabs, root, "https://another-source.example/", true);
        assert_eq!(tabs.active().map(|tab| tab.id), Some(root));
        assert_eq!(run.resolve(2), None);
        assert_eq!(run.resolve(3), Some(unrelated));
        assert_eq!(run.resolve(4), Some(background));
    }

    fn tab(tabs: &Tabs, id: TabId) -> &browser_core::Tab {
        tabs.iter().find(|tab| tab.id == id).unwrap()
    }

    #[test]
    fn the_run_goes_to_a_tab_of_the_persons_works_in_a_group_and_gives_everything_back() {
        let mut tabs = Tabs::default();
        let theirs = tabs.open("https://mail.example/".into());
        assert!(tabs.group_tabs(&[theirs], "Mail", GroupColor::Red));
        let root = tabs.open("https://workspace.example/".into());
        let mut run = RunTabs::new(root);
        run.start_group(&mut tabs);
        assert_eq!(tab(&tabs, root).group.as_deref(), Some("Sid"));
        // A tab the run opens joins its group.
        let opened = run.open(&mut tabs, root, "https://source.example/", true);
        assert_eq!(tab(&tabs, opened).group.as_deref(), Some("Sid"));
        // The person's tab is listed with a number, and going to it makes it the run's.
        let listed = run.list(&tabs, root);
        let number = listed
            .iter()
            .find(|info| info.url == "https://mail.example/")
            .unwrap()
            .number;
        assert_eq!(run.resolve(number), Some(theirs));
        run.adopt(&mut tabs, theirs);
        assert!(run.contains(theirs));
        assert_eq!(tab(&tabs, theirs).group.as_deref(), Some("Sid"));
        // It is never closed by the run.
        assert!(run.leave(&mut tabs, root, Some(number), true).is_err());
        // At the end every tab is back in its own group, or in none.
        run.release_group(&mut tabs);
        assert_eq!(tab(&tabs, theirs).group.as_deref(), Some("Mail"));
        assert_eq!(tab(&tabs, theirs).group_color, GroupColor::Red);
        assert!(tab(&tabs, root).group.is_none());
        assert!(tab(&tabs, opened).group.is_none());
        // Its own tab that nothing was typed in closes; the person's stays.
        let closing = run.drain_temporary();
        assert!(closing.contains(&opened));
        assert!(!closing.contains(&theirs));
    }

    #[test]
    fn ending_a_run_closes_its_unwritten_tabs_and_keeps_the_original_and_any_written_one() {
        let mut tabs = Tabs::default();
        let unrelated = tabs.open("https://unrelated.example/".into());
        let root = tabs.open("https://workspace.example/draft".into());
        let mut run = RunTabs::new(root);

        let source = run.open(&mut tabs, root, "https://source.example/", true);
        let draft = run.open(&mut tabs, root, "https://editor.example/new", true);
        let other = run.open(&mut tabs, root, "https://other.example/", true);
        run.mark_written(draft);
        run.mark_written(root);

        assert_eq!(run.root(), root);
        assert_eq!(run.drain_temporary(), vec![source, other]);
        assert!(run.contains(root));
        assert!(run.contains(draft));
        assert!(!run.contains(source));
        assert!(!run.contains(other));
        assert!(tabs.iter().any(|tab| tab.id == unrelated));
        assert!(tabs.iter().any(|tab| tab.id == draft));
        assert!(run.drain_temporary().is_empty());
    }
}
