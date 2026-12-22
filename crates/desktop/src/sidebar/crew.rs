//! The pieces of a run's task that are worked on side by side, in the panel's chat (docs/agent-sidebar.md): one card,
//! whose lines change in place (`agent_home::run_card::crew_card`), and what a press on it does.

use std::fmt::Write as _;

use agent_home::run_card::{CrewCard, CrewPress, CrewSays, crew_card};
use browser_core::TabId;
use gpui::{Context, Div, Window};
use sid_harness::mission::{Crew, Intent, Piece, PieceId, PieceState};

use super::{Entry, Sidebar};
use crate::{
    chrome::KeepsPress,
    lively::Palette,
    locale::{phrase, t},
    window::BrowserWindow,
};

#[cfg(test)]
mod tests;

impl Sidebar {
    /// How a piece of the task stands now. The crews of a run are counted anew by each run: it is of the last crew of its
    /// number.
    pub(super) fn piece(&mut self, id: PieceId, piece: &Piece) {
        self.transcript.iter_mut().rev().any(|entry| match entry {
            Entry::Crew { crew, .. } => crew.take(id, piece),
            _ => false,
        });
    }

    /// The run is over, and with it every piece of its task.
    pub(super) fn end_crews(&mut self) {
        for entry in &mut self.transcript {
            if let Entry::Crew { crew, .. } = entry {
                crew.end();
            }
        }
    }

    /// The pieces the run that is on has at work, or that wait for the person.
    pub(super) fn crew_on(&self) -> Option<&Crew> {
        let crew = self.transcript.iter().rev().find_map(|entry| match entry {
            Entry::Crew { crew, .. } => Some(crew),
            _ => None,
        });
        crew.filter(|crew| !crew.is_over())
    }

    /// What holds the run that is on up, in its words. While pieces of the task are worked on side by side it says how far
    /// they are, which holds nothing up.
    pub(super) fn held(&self) -> Option<&str> {
        self.status.as_deref().filter(|_| self.crew_on().is_none())
    }

    /// Whether the run that is on waits for the person: for an answer, for their hand on a page, or, while the rest of the
    /// task goes on, for either at one piece of it.
    pub(super) fn needs_person(&self) -> bool {
        self.waiting
            || self.awaiting
            || !self.questions.is_empty()
            || self.crew_on().is_some_and(Crew::waits)
    }

    /// The card of `crew`, the entry at `index`.
    pub(super) fn crew(
        &self,
        index: usize,
        crew: &Crew,
        open: bool,
        palette: Palette,
        cx: &Context<BrowserWindow>,
    ) -> Div {
        let card = CrewCard {
            key: format!("crew-{index}"),
            crew,
            open,
            // Once nothing goes on without the person, the run's own card asks for their word.
            asks_word: !self.waiting,
            dark: palette.dark,
        };
        crew_card(
            card,
            &says,
            cx,
            move |browser: &mut BrowserWindow, press, window, cx| {
                browser.press_crew(index, press, window, cx);
            },
        )
        .keeps_press()
    }

    /// Opens or folds the list of the crew at `index`. The chat stays where it is.
    fn open_crew(&mut self, index: usize, opened: bool) {
        if let Some(Entry::Crew { open, .. }) = self.transcript.get_mut(index) {
            *open = opened;
            self.scroll.moved();
        }
    }

    /// The tab a piece of the task of the chat on screen is worked on in, or was left open in for the person.
    pub(super) fn tab_of(&self, piece: PieceId) -> Option<TabId> {
        let at_work = self.run.as_ref().and_then(|run| run.tab_of(piece));
        let left = || self.left_open.iter().find(|(of, _)| *of == piece);
        at_work.or_else(|| left().map(|(_, tab)| *tab))
    }

    /// The tab of the piece at this place of the crew at `index`, while there is one, and the page the piece was on.
    fn page_of(&self, index: usize, place: usize) -> Option<(Option<TabId>, String)> {
        let of = |entry: &Entry| match entry {
            Entry::Crew { crew, .. } => Some(crew.number),
            _ => None,
        };
        let Entry::Crew { crew, .. } = self.transcript.get(index)? else {
            return None;
        };
        // Only the last crew of a number is one of the run whose tabs there are.
        let has_tabs = !self.transcript[index + 1..]
            .iter()
            .any(|later| of(later) == Some(crew.number));
        let id = PieceId {
            crew: crew.number,
            piece: u32::try_from(place + 1).ok()?,
        };
        let tab = self.tab_of(id).filter(|_| has_tabs);
        Some((tab, crew.pieces.get(place)?.page.clone()))
    }
}

impl BrowserWindow {
    fn press_crew(
        &mut self,
        index: usize,
        press: CrewPress,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        match press {
            CrewPress::Open(open) => {
                self.sidebar.open_crew(index, open);
                cx.notify();
            }
            CrewPress::Continue => {
                self.act_on_mission(Intent::Continue, cx);
            }
            CrewPress::Show(place) => {
                if let Some((tab, page)) = self.sidebar.page_of(index, place) {
                    self.show_piece(tab, page, window, cx);
                }
            }
        }
    }

    /// Shows the page of a piece of a task: its own tab, else a tab of the window that is on that page, else the page in a
    /// new tab.
    pub(super) fn show_piece(
        &mut self,
        tab: Option<TabId>,
        page: String,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let own = tab.filter(|tab| self.tabs.iter().any(|known| known.id == *tab));
        let on_page = || self.tabs.iter().find(|tab| tab.address == page);
        match own.or_else(|| on_page().map(|tab| tab.id)) {
            Some(tab) => self.activate_search_result(tab, window, cx),
            None if !page.is_empty() => self.open_url(page, true, window, cx),
            None => {}
        }
    }
}

fn says(says: CrewSays) -> String {
    match says {
        CrewSays::Done(done, of) => phrase("{} of {} done", &[&done, &of]),
        CrewSays::ShowAll(of) => phrase("Show all {}", &[&of]),
        CrewSays::ShowFewer => t("Show fewer").to_owned(),
        CrewSays::Continue => t("Continue").to_owned(),
    }
}

/// The crew in a line.
pub(super) fn line(crew: &Crew) -> String {
    let done = crew.count(PieceState::Done);
    phrase(
        "{}: {} of {} done",
        &[&crew.title, &done, &crew.pieces.len()],
    )
}

/// The crew in the log a person takes away: how each piece stands, with its last words and its page.
pub(super) fn log_text(crew: &Crew) -> String {
    let mut text = line(crew);
    for piece in &crew.pieces {
        let _ = write!(text, "\n    - {} · {:?}", piece.title, piece.state);
        for more in [&piece.said, &piece.page] {
            if !more.is_empty() {
                let _ = write!(text, " · {more}");
            }
        }
    }
    text
}
