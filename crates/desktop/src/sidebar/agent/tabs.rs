use browser_core::{TabId, Tabs, web_address};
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
}

pub(super) struct RunTabs {
    entries: Vec<RunTab>,
    next: u32,
}

impl RunTabs {
    pub(super) fn new(root: TabId) -> Self {
        Self {
            entries: vec![RunTab {
                id: root,
                number: 1,
                from: None,
                written: false,
            }],
            next: 2,
        }
    }

    pub(super) fn contains(&self, id: TabId) -> bool {
        self.entries.iter().any(|entry| entry.id == id)
    }

    pub(super) fn list(&self, tabs: &Tabs, current: TabId) -> Vec<TabInfo> {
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
        if at == 0 {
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
        self.entries.remove(at);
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
                    .ok_or_else(|| "That tab is no longer part of this run.".to_owned())?;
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
        assert_eq!(views.len(), 2);
        assert_eq!(views[0].state, TabState::Waiting);
        assert_eq!(views[1].from, Some(1));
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
        assert_eq!(run.resolve(3), Some(background));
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
