//! The parts of a run's task that are worked on at the same time (`sid_harness::conduct::RunHost::beside`): each a run in a
//! tab of its own, behind the one in front, heard with the run that gave it out. What the parts are, how many and how they
//! go on is the harness's; what is kept here is their tabs.

mod room;
#[cfg(test)]
mod tests;

pub(super) use room::{carried, has_room};

use std::sync::{
    Arc,
    atomic::AtomicBool,
    mpsc::{self, Receiver, Sender, TryRecvError},
};

use browser_core::{NEW_TAB, TabId, Tabs};
use engine_cef::Engine;
use sid_harness::{browse::Hand, mission::PieceId};

use super::{Event, Run, site_pages, tabs::RunTabs};

/// A part that begins, as the run's thread asks a tab for it.
pub(crate) struct NewPart {
    pub piece: PieceId,
    /// What its browser asks of the window.
    pub events: Receiver<Event>,
    pub hand: Hand,
    /// Stops it alone. The run that gave it out goes on.
    pub stopped: Arc<AtomicBool>,
    /// Where the window says whether it has a tab.
    pub opened: Sender<bool>,
}

pub(super) struct Part {
    piece: PieceId,
    run: Run,
}

/// What comes from a part next.
enum Heard {
    Asks(Event),
    Nothing,
    Over(Left),
}

/// What becomes of the tabs of a part.
#[derive(Clone, Copy, Debug, PartialEq)]
enum Left {
    /// It is done with them: they close.
    Closed,
    /// The person has something to do in the one it was in. That one stays, and what was typed into.
    ForThem,
    /// It was stopped on its way: what was typed into stays.
    Stopped,
}

impl Part {
    fn hear(&self, tabs: &Tabs) -> Heard {
        // The person closed its tab: it ends, and the others go on.
        if !tabs.iter().any(|tab| tab.id == self.run.tab) {
            return Heard::Over(Left::Closed);
        }
        match self.run.events.try_recv() {
            Ok(event) => ending(&event).map_or(Heard::Asks(event), Heard::Over),
            Err(TryRecvError::Empty) => Heard::Nothing,
            Err(TryRecvError::Disconnected) => Heard::Over(Left::Closed),
        }
    }

    /// How it is left as its run stops: on its way, or as it said when it was over by then and not heard yet.
    fn stopped(&self) -> Left {
        let said = self.run.events.try_iter().find_map(|event| ending(&event));
        said.unwrap_or(Left::Stopped)
    }
}

fn ending(event: &Event) -> Option<Left> {
    match event {
        Event::Over(true) => Some(Left::ForThem),
        Event::Over(false) => Some(Left::Closed),
        _ => None,
    }
}

impl Run {
    /// Opens a tab for a part that begins, after the last part's and among the run's own. None when there is no room for one
    /// more, or nobody waits for it.
    pub(super) fn begin_part(
        &mut self,
        new: NewPart,
        has_room: bool,
        tabs: &mut Tabs,
    ) -> Option<TabId> {
        let Some(set) = self.tab_set.as_mut().filter(|_| has_room) else {
            let _ = new.opened.send(false);
            return None;
        };
        let last = self.parts.iter().rev().map(|part| part.run.tab);
        let after = last
            .chain([self.tab])
            .find(|id| tabs.iter().any(|tab| tab.id == *id))?;
        let tab = tabs.open_behind(after, NEW_TAB.into());
        set.join_group(tabs, tab);
        if new.opened.send(true).is_err() {
            // Nobody waits for it any more.
            tabs.detach(tab);
            return None;
        }
        let mut run = Run::on(tab, new.events, mpsc::channel().0, new.stopped, new.hand);
        run.tab_set = Some(RunTabs::of_part(tab));
        run.in_background = true;
        // While the person has the run's tabs, this one waits as the others do.
        if self.hand.is_held() {
            run.hand.take();
        }
        self.parts.push(Part {
            piece: new.piece,
            run,
        });
        Some(tab)
    }

    /// The next thing a part asks of the window, after everything a run answers itself was answered, and whether its page is
    /// in front. None once no part asks anything more. `front` is the tab the person looks at.
    pub(crate) fn hear_parts(
        &mut self,
        front: Option<TabId>,
        engine: &mut Engine,
        tabs: &mut Tabs,
    ) -> Option<(Event, bool)> {
        let mut at = 0;
        while let Some(part) = self.parts.get_mut(at) {
            let visible = front == Some(part.run.tab);
            part.run.set_in_background(!visible);
            match part.hear(tabs) {
                Heard::Asks(event) => {
                    let asked = part.run.dispatch(event, engine, tabs, visible);
                    if let Some(event) = asked {
                        return Some((event, visible));
                    }
                }
                Heard::Nothing => at += 1,
                Heard::Over(left) => {
                    self.end_part(at, left, engine, tabs);
                    return Some((Event::TabChanged, false));
                }
            }
        }
        None
    }

    /// Ends the part that works on `page`, which cannot be worked on any longer. Whether there is one.
    pub(crate) fn lose_part(&mut self, page: TabId, engine: &mut Engine, tabs: &mut Tabs) -> bool {
        let at = self.parts.iter().position(|part| part.run.tab == page);
        if let Some(at) = at {
            self.end_part(at, Left::Closed, engine, tabs);
        }
        at.is_some()
    }

    /// Ends the parts still at work, with the run.
    pub(super) fn stop_parts(&mut self, engine: &mut Engine, tabs: &mut Tabs) {
        while let Some(last) = self.parts.len().checked_sub(1) {
            let left = self.parts[last].stopped();
            self.end_part(last, left, engine, tabs);
        }
    }

    fn end_part(&mut self, at: usize, left: Left, engine: &mut Engine, tabs: &mut Tabs) {
        let mut part = self.parts.remove(at);
        part.run.let_go(engine);
        for id in self.take_tabs(part, left, tabs) {
            site_pages::close(engine, id);
        }
    }

    /// Takes the tabs of a part that is over out of the window, and returns them. The ones that stay for the person are the
    /// run's from then on (`kept`).
    fn take_tabs(&mut self, part: Part, left: Left, tabs: &mut Tabs) -> Vec<TabId> {
        let Part { piece, mut run } = part;
        let Some(mut set) = run.tab_set.take() else {
            return Vec::new();
        };
        // The one the person looks at is not taken from under their eyes.
        let front = tabs.active().map(|tab| tab.id);
        let its = Some(run.tab).filter(|_| left == Left::ForThem);
        let stay: Vec<TabId> = front.into_iter().chain(its).collect();
        let closing = set.drain_part(&stay, left != Left::Closed);
        for id in &closing {
            tabs.detach(*id);
        }
        let mut kept: Vec<TabId> = set
            .ids()
            .filter(|id| tabs.iter().any(|tab| tab.id == *id))
            .collect();
        // The one it was in is the first that is looked for.
        kept.sort_by_key(|id| *id != run.tab);
        self.kept.extend(kept.into_iter().map(|id| (piece, id)));
        closing
    }

    /// The tab a piece of the task is worked on in, or the one left open of it.
    pub(crate) fn tab_of(&self, piece: PieceId) -> Option<TabId> {
        let at_work = self.parts.iter().find(|part| part.piece == piece);
        let left = || self.kept.iter().find(|(of, _)| *of == piece);
        at_work
            .map(|part| part.run.tab)
            .or_else(|| left().map(|(_, tab)| *tab))
    }

    /// The tabs the parts at work are in.
    pub(super) fn tabs_of_parts(&self) -> Vec<TabId> {
        let sets = self.part_runs().filter_map(|run| run.tab_set.as_ref());
        sets.flat_map(RunTabs::ids).collect()
    }

    /// The runs of the parts at work.
    pub(in crate::sidebar) fn part_runs(&self) -> impl Iterator<Item = &Run> {
        self.parts.iter().map(|part| &part.run)
    }

    pub(in crate::sidebar) fn part_runs_mut(&mut self) -> impl Iterator<Item = &mut Run> {
        self.parts.iter_mut().map(|part| &mut part.run)
    }
}
