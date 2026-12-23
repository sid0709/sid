//! The runs of the chat as cards (docs/agent-sidebar.md): what the panel knows of a run, for its card, and what a press
//! on one does. `agent_home::run_card` groups the record into cards and draws them.

mod lines;
mod says;
#[cfg(test)]
mod tests;

use agent_home::run_card::{
    Act, Block, Card, Draw, Live, On, Open, Press, RunCard, Stands, blocks, run_card,
};
use browser_core::Tab;
use design_tokens::{Tokens, agent, run::PAD};
use gpui::{AnyElement, Context, Div, FontWeight, SharedString, Window, div, img, prelude::*, px};
use sid_harness::mission::{AskKind, AskState, Intent, MissionSnapshot, RunState};

use super::{Entry, Sidebar, composer::site_name, timer::live_row, view::site_tile};
use crate::{chrome::KeepsPress, lively::Palette, locale::t, window::BrowserWindow};

/// What the chat shows of the run that is on.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Shown {
    /// None is on, or what is on is no run of the record, as a question about words the person picked.
    Nothing,
    /// A row, which has no buttons.
    Row,
    Card,
}

impl Sidebar {
    /// The chat's record on its `flow`: each run as its card, after what the person asked, and every other entry by
    /// itself. Also what it shows of the run that is on. `vault` and `inner` as for `entry`.
    pub(super) fn record(
        &self,
        mut flow: Div,
        browser: &BrowserWindow,
        vault: bool,
        inner: f32,
        palette: Palette,
        cx: &Context<BrowserWindow>,
    ) -> (Div, Shown) {
        let mut live = self.live(browser, palette.dark);
        let on = live.as_ref().map(|live| On {
            stages: self.timer.stages(),
            waits: live.stands != Stands::Working,
        });
        let mut shown = Shown::Nothing;
        for block in blocks(&lines::lines(&self.transcript), on) {
            let drawn = match block {
                // Their cards are drawn: the words are only the names on them.
                Block::Entry(at) if self.said_by_files(at) => continue,
                Block::Entry(at) => self.entry(at, &self.transcript[at], vault, inner, palette, cx),
                Block::Run(run) => {
                    let live = live.take_if(|_| run.end.is_none());
                    if live.is_some() {
                        shown = Shown::Card;
                    }
                    self.run_card(&run, live, vault, inner, palette, cx)
                }
                Block::Quiet { on: true, now, .. } => {
                    shown = Shown::Row;
                    flow = flow.child(self.quiet_run(now, palette));
                    match self.count() {
                        Some(count) => live_row(palette, count),
                        None => continue,
                    }
                }
                Block::Quiet { on: false, .. } => continue,
            };
            flow = flow.child(drawn);
        }
        (flow, shown)
    }

    /// The run that is on, as far as the record does not say it.
    fn live(&self, browser: &BrowserWindow, dark: bool) -> Option<Live<'_>> {
        let run = self.run.as_ref()?;
        let mission = self.missions.snapshot(&self.mission)?;
        let tab = browser.tabs.iter().find(|tab| tab.id == run.tab);
        let in_front = match browser.tabs.active_split() {
            Some((left, right)) => run.tab == left || run.tab == right,
            None => browser.tabs.active().is_some_and(|tab| tab.id == run.tab),
        };
        Some(Live {
            stands: stands(mission),
            held: self.held(),
            site: tab.and_then(|tab| site(browser, tab, dark)),
            can_take_over: mission.can_take_over(),
            behind: tab.is_some() && !in_front,
        })
    }

    fn run_card(
        &self,
        run: &RunCard<'_>,
        live: Option<Live<'_>>,
        vault: bool,
        inner: f32,
        palette: Palette,
        cx: &Context<BrowserWindow>,
    ) -> Div {
        let request = run.request;
        let within = inner - 2. * f32::from(PAD);
        let entry = |at: usize| {
            let entry = &self.transcript[at];
            self.entry(at, entry, vault, within, palette, cx)
                .into_any_element()
        };
        let ended = |at: &usize| matches!(self.transcript[*at], Entry::Took { .. });
        let took = match live {
            Some(_) => self
                .count()
                .map(|count| live_row(palette, count).into_any_element()),
            None => run.record.last().copied().filter(ended).map(entry),
        };
        let card = Card {
            key: request,
            run,
            open: self.opened.get(&request).copied().unwrap_or_default(),
            live,
            took,
            dark: palette.dark,
        };
        let draw = Draw {
            words: &|text| self.words.text(text.to_owned()),
            entry: &entry,
            say: &says::says,
        };
        run_card(
            card,
            &draw,
            cx,
            move |browser: &mut BrowserWindow, press, window, cx| {
                browser.press_run(request, press, window, cx);
            },
        )
        .keeps_press()
    }

    /// A run that told nothing yet but where it is: the agent's mark with that, or with what holds the run up.
    fn quiet_run(&self, now: Option<&str>, palette: Palette) -> Div {
        let tokens = Tokens::of(palette.dark);
        let (words, color) = match self.held() {
            Some(held) => (held, tokens.waiting),
            None => (now.unwrap_or_else(|| t("Working")), tokens.ink),
        };
        div()
            .flex()
            .gap(agent::REPLY_GAP)
            .child(
                div()
                    .flex_none()
                    .child(design_ui::agent_mark(agent::REPLY_MARK)),
            )
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .text_size(px(14.))
                    .line_height(px(22.))
                    .font_weight(FontWeight::MEDIUM)
                    .text_color(color)
                    .child(self.words.text(words.to_owned())),
            )
    }

    /// The person opened or folded a part of the card of the run asked for at `request`. The chat stays where it is, so
    /// that they read what they opened from its start.
    fn open_run(&mut self, request: usize, open: Open) {
        self.opened.insert(request, open);
        self.scroll.moved();
    }
}

impl BrowserWindow {
    /// A press on the card of the run asked for at `request` in the record.
    fn press_run(
        &mut self,
        request: usize,
        press: Press,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        match press {
            Press::Open(open) => {
                self.sidebar.open_run(request, open);
                cx.notify();
            }
            Press::Act(Act::TakeOver) => self.take_over(window, cx),
            Press::Act(Act::GiveBack) => {
                self.act_on_mission(Intent::GiveBack, cx);
            }
            Press::Act(Act::Continue) => {
                self.act_on_mission(Intent::Continue, cx);
            }
            Press::Act(Act::Stop) => self.stop_agent(t("Stopped."), cx),
            Press::Act(Act::ShowTab) => {
                if let Some(tab) = self.sidebar.run.as_ref().map(|run| run.tab) {
                    self.activate_search_result(tab, window, cx);
                }
            }
            Press::Act(Act::Watch) => self.show_full_agent(window, cx),
        }
    }
}

/// How the run that is on stands. A question of a run before it can still be open, and is none of its own.
fn stands(mission: &MissionSnapshot) -> Stands {
    let asks = |is: fn(&AskKind) -> bool| {
        let mut asks = mission.asks.iter();
        asks.any(|ask| ask.id.leg == mission.leg && ask.state == AskState::Open && is(&ask.kind))
    };
    match mission.run {
        _ if mission.taken => Stands::Taken,
        _ if asks(AskKind::is_decision) => Stands::Leave,
        _ if asks(|kind| *kind == AskKind::Reply) => Stands::Answer,
        // The person does something on the page, and says so with Continue. A value they enter there is one of those.
        RunState::Handoff { .. } => Stands::Hand,
        RunState::Awaiting { .. } if asks(|kind| *kind == AskKind::Private) => Stands::Hand,
        RunState::Awaiting { .. } => Stands::Answer,
        _ if asks(AskKind::is_detail) => Stands::Answer,
        _ => Stands::Working,
    }
}

/// The site a tab is on: its icon, else the first letter of its name, and the name.
fn site(browser: &BrowserWindow, tab: &Tab, dark: bool) -> Option<(AnyElement, SharedString)> {
    let name = site_name(&tab.address)?;
    let icon = match browser.favicon(tab) {
        Some(image) => img(image)
            .size(px(15.))
            .flex_none()
            .rounded(px(4.))
            .into_any_element(),
        None => site_tile(&tab.address, dark).into_any_element(),
    };
    Some((icon, name.into()))
}
