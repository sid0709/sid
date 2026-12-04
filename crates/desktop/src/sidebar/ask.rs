//! What a run's vault work leaves in the chat: a question for a detail of the person's, as a card
//! with a box of its own; the answers a run offers to keep; and the yes or no a run stopped on.
//! Nothing is kept unless the person says so.

use gpui::{
    AppContext as _, Context, Div, ElementId, Entity, FontWeight, SharedString, Stateful, div,
    prelude::*, px, rgb,
};
use memory_vault::asks::{self, Answered, Reply};
use sid_harness::{learn::Proposal, run::Question};

use crate::{
    address_bar::{AddressBar, Submit},
    icons::icon,
    lively::{ACCENT, Palette},
    window::BrowserWindow,
};

use super::{Command, Entry, Sidebar, composer::tip};

const KEEP_PRIVATE_HELP: &str =
    "Kept in your vault as a private detail: the agent types it without ever reading it.";
/// The narrowest a button of the page's answers is, and the space between two.
const OPTION_WIDTH: f32 = 96.;
const OPTION_GAP: f32 = 6.;

/// A run's question for a detail of the person's, which the run must not make up.
#[derive(Clone)]
pub(super) struct Ask {
    card: u64,
    /// The run that asked, counted: the ids of questions repeat from run to run.
    run: u64,
    question: Question,
    state: State,
    /// The run had nothing else left to do, and waited for this answer.
    waited: bool,
    /// What went wrong with the last answer, when something did.
    note: &'static str,
    keep_private: bool,
    field: Entity<AddressBar>,
}

#[derive(Clone)]
enum State {
    Open,
    /// Answered, with what the card says of the answer from then on.
    Answered(String),
    Skipped,
}

/// The answers a run offers to keep.
#[derive(Clone)]
pub(super) struct Offer {
    card: u64,
    answers: Vec<(Proposal, Keeping)>,
}

#[derive(Clone, Copy, PartialEq)]
enum Keeping {
    Open,
    Saved,
    Skipped,
}

/// A yes-or-no question about the person that a run stopped on.
#[derive(Clone)]
pub(super) struct Fact {
    card: u64,
    question: String,
    pressed: bool,
    /// What was kept of the answer.
    saved: String,
}

/// Whether a question asks for a detail of the person's, which has a card with a box of its own.
pub(super) fn asks_detail(question: &Question) -> bool {
    !question.about.is_empty() && !question.needs_decision()
}

impl Sidebar {
    fn next_card(&mut self) -> u64 {
        self.cards += 1;
        self.cards
    }

    /// Puts the card of a question for a detail in the chat, once. Whether it is new.
    pub(super) fn add_ask(&mut self, question: Question, cx: &mut Context<BrowserWindow>) -> bool {
        let run = self.runs;
        if self.transcript.iter().any(
            |entry| matches!(entry, Entry::Ask(ask) if ask.run == run && ask.question.id == question.id),
        ) {
            return false;
        }
        let placeholder = if question.options.is_empty() {
            "Your answer"
        } else {
            "Or type your answer"
        };
        let field = cx.new(|cx| AddressBar::with_placeholder(cx, "", placeholder));
        field.update(cx, |field, cx| field.set_masked(question.private, cx));
        // Send can be pressed once something is typed.
        cx.observe(&field, |_, _, cx| cx.notify()).detach();
        let card = self.next_card();
        self.append(Entry::Ask(Box::new(Ask {
            card,
            run,
            keep_private: question.private,
            question,
            state: State::Open,
            waited: false,
            note: "",
            field,
        })));
        true
    }

    /// Marks the question a run waits for, with nothing else left to do.
    pub(super) fn await_answer(&mut self, question: &str) {
        self.waiting = true;
        self.awaiting = true;
        let run = self.runs;
        for entry in &mut self.transcript {
            if let Entry::Ask(ask) = entry
                && ask.run == run
                && ask.question.id == question
            {
                ask.waited = true;
            }
        }
    }

    pub(super) fn add_offer(&mut self, proposals: Vec<Proposal>) {
        let card = self.next_card();
        self.append(Entry::Offer(Offer {
            card,
            answers: proposals
                .into_iter()
                .map(|proposal| (proposal, Keeping::Open))
                .collect(),
        }));
    }

    /// Puts the buttons of a yes-or-no question in the chat, in place of its plain card.
    pub(super) fn add_fact(&mut self, question: String) {
        self.questions
            .retain(|asked| asked.needs_decision() || asked.text != question);
        let card = self.next_card();
        self.append(Entry::Fact(Fact {
            card,
            question,
            pressed: false,
            saved: String::new(),
        }));
    }

    fn ask_mut(&mut self, card: u64) -> Option<&mut Ask> {
        self.transcript.iter_mut().find_map(|entry| match entry {
            Entry::Ask(ask) if ask.card == card && matches!(ask.state, State::Open) => {
                Some(ask.as_mut())
            }
            _ => None,
        })
    }

    fn proposal_mut(&mut self, card: u64, at: usize) -> Option<&mut (Proposal, Keeping)> {
        self.transcript.iter_mut().find_map(|entry| match entry {
            Entry::Offer(offer) if offer.card == card => offer
                .answers
                .get_mut(at)
                .filter(|(_, keeping)| *keeping == Keeping::Open),
            _ => None,
        })
    }

    fn fact_mut(&mut self, card: u64) -> Option<&mut Fact> {
        self.transcript.iter_mut().find_map(|entry| match entry {
            Entry::Fact(fact) if fact.card == card && !fact.pressed => Some(fact),
            _ => None,
        })
    }
}

impl BrowserWindow {
    /// Answers a run's question for a detail, from its card: the vault keeps the answer under
    /// `Answers/`, where every later run finds it, and it goes to the run while it goes on, or on
    /// with the task once it has ended.
    fn answer_ask(&mut self, card: u64, option: Option<String>, cx: &mut Context<Self>) {
        let Some(ask) = self.sidebar.ask_mut(card) else {
            return;
        };
        let text = option.unwrap_or_else(|| ask.field.read(cx).text().to_owned());
        if text.trim().is_empty() {
            return;
        }
        let (run, id, private) = (ask.run, ask.question.id.clone(), ask.keep_private);
        let (about, question) = (ask.question.about.clone(), ask.question.text.clone());
        if self.sidebar.run.is_none() && !self.sidebar_is_free(cx) {
            return;
        }
        let kept = match self.profile_vault(cx) {
            Some(vault) => vault.update(cx, |vault, cx| {
                vault.change(cx, |store| {
                    store.answer_detail(&about, &question, &text, private)
                })
            }),
            None => asks::answer_unkept(&about, &question, &text, private),
        };
        let answered = match kept {
            Ok(Some(answered)) => answered,
            Ok(None) => return,
            Err(note) => {
                if let Some(ask) = self.sidebar.ask_mut(card) {
                    ask.note = note;
                    cx.notify();
                }
                return;
            }
        };
        let Answered {
            card: kept,
            said,
            reply,
            follow_up,
        } = answered;
        if let Some(ask) = self.sidebar.ask_mut(card) {
            ask.note = "";
            ask.state = State::Answered(kept);
        }
        self.sidebar.append(Entry::User(said));
        if self.sidebar.run.is_none() {
            self.go_on(follow_up, cx);
        } else {
            // The run that asked hears its answer under the question's id; a later one as news.
            let asked = run == self.sidebar.runs;
            let command = match reply {
                Reply::Text(text) if asked => Command::Answer {
                    id,
                    text,
                    allow: None,
                },
                Reply::Text(_) => Command::Message(follow_up),
                Reply::Private { key, label, value } => Command::Private {
                    id: if asked { id } else { String::new() },
                    key,
                    label,
                    value,
                },
            };
            self.send_agent_command(command, cx);
        }
        cx.notify();
    }

    /// Leaves a question for a detail unanswered: a run that goes on does without it and leaves
    /// the field for the person.
    fn skip_ask(&mut self, card: u64, cx: &mut Context<Self>) {
        let Some(ask) = self.sidebar.ask_mut(card) else {
            return;
        };
        ask.state = State::Skipped;
        let (run, id) = (ask.run, ask.question.id.clone());
        if run == self.sidebar.runs {
            // A run stopped for the person stays so until they say to go on.
            self.tell_agent(Command::Skip(id), cx);
        }
        cx.notify();
    }

    fn keep_privately(&mut self, card: u64, cx: &mut Context<Self>) {
        if let Some(ask) = self.sidebar.ask_mut(card) {
            ask.keep_private = !ask.keep_private;
            let (field, private) = (ask.field.clone(), ask.keep_private);
            field.update(cx, |field, cx| field.set_masked(private, cx));
            cx.notify();
        }
    }

    fn answer_proposal(&mut self, card: u64, at: usize, keep: bool, cx: &mut Context<Self>) {
        let Some((proposal, _)) = self.sidebar.proposal_mut(card, at) else {
            return;
        };
        let (title, text) = (proposal.title.clone(), proposal.text.clone());
        if keep {
            let Some(vault) = self.profile_vault(cx) else {
                return;
            };
            vault.update(cx, |vault, cx| {
                vault.change(cx, |store| store.add_answer(&title, &text));
            });
        }
        if let Some((_, keeping)) = self.sidebar.proposal_mut(card, at) {
            *keeping = if keep {
                Keeping::Saved
            } else {
                Keeping::Skipped
            };
        }
        cx.notify();
    }

    /// Keeps the Yes or No pressed under a question a run stopped on, and goes on with the task.
    fn answer_fact(&mut self, card: u64, yes: bool, cx: &mut Context<Self>) {
        if self.sidebar.working() {
            return;
        }
        let Some(question) = self
            .sidebar
            .fact_mut(card)
            .map(|fact| fact.question.clone())
        else {
            return;
        };
        if self.sidebar.run.is_none() && !self.sidebar_is_free(cx) {
            return;
        }
        let (saved, message) = match self.profile_vault(cx) {
            Some(vault) => {
                let fact = vault.update(cx, |vault, cx| {
                    vault.change(cx, |store| store.answer_fact(&question, yes))
                });
                (fact.saved, fact.message)
            }
            None => (String::new(), asks::fact_message(&question, yes)),
        };
        if let Some(fact) = self.sidebar.fact_mut(card) {
            fact.pressed = true;
            fact.saved = saved;
        }
        if self.sidebar.run.is_none() {
            self.go_on(message, cx);
        } else {
            self.sidebar.append(Entry::User(message.clone()));
            self.send_agent_command(Command::Message(message), cx);
        }
        cx.notify();
    }

    /// Goes on with a task whose run has ended, in the tab on screen.
    fn go_on(&mut self, task: String, cx: &mut Context<Self>) {
        if let Some(tab) = self.tabs.active().map(|tab| tab.id) {
            self.begin_agent_run(tab, task, cx);
        }
    }

    /// Whether the panel can start on a task now.
    fn sidebar_is_free(&mut self, cx: &mut Context<Self>) -> bool {
        if self.full_run.is_some() {
            self.sidebar.append(Entry::Activity(
                "Open Full Agent to reply to or stop its active mission.".into(),
            ));
            cx.notify();
            return false;
        }
        !self.sidebar.has_run()
    }
}

/// A card of the chat: raised while it waits for the person, flat once it asks nothing.
fn card(palette: Palette, decides: bool) -> Div {
    // The surface's line takes the 14th point of the padding.
    let card = palette.card().p(px(13.)).flex().flex_col();
    if decides {
        card.shadow(palette.raised_lift())
    } else {
        card
    }
}

/// The system font's medium weighs 530, and a request for 500 falls back to regular.
const MEDIUM: FontWeight = FontWeight(530.);

/// What a card says, with 3 points between its lines and none above the first or under the last.
fn prose(text: impl Into<SharedString>, color: u32) -> Div {
    words(text, 14., 20., color).my(px(-1.5))
}

/// Words of a card, in a size and its line.
fn words(text: impl Into<SharedString>, size: f32, line: f32, color: u32) -> Div {
    div()
        .text_size(px(size))
        .line_height(px(line))
        .text_color(rgb(color))
        .child(text.into())
}

/// The pill: Sid's blue on its shadow for the one button to press (`primary`), else white with the
/// control line. A blue one that cannot be pressed yet is flat grey.
fn pill(
    id: impl Into<ElementId>,
    label: impl Into<SharedString>,
    primary: bool,
    height: f32,
    room: Option<f32>,
    enabled: bool,
    palette: Palette,
) -> Stateful<Div> {
    // An answer gets `room` for its words and ends a long one with "…". Clamped to a line rather
    // than kept from wrapping: GPUI measures words that never wrap once, before it knows the room.
    let words = div().child(label.into());
    let words = match room {
        Some(room) => words
            .w(px(room))
            .line_clamp(1)
            .text_ellipsis()
            .text_center(),
        None => words.whitespace_nowrap(),
    };
    let pill = div()
        .id(id)
        .h(px(height))
        .flex_none()
        .flex()
        .items_center()
        .justify_center()
        .px(px(14.))
        .rounded_full()
        .text_size(px(13.))
        .line_height(px(16.))
        .font_weight(FontWeight::SEMIBOLD)
        .child(words);
    if primary && enabled {
        pill.bg(rgb(ACCENT))
            .text_color(rgb(0xffffff))
            .shadow(palette.button_lift(ACCENT, 0.30))
            .cursor_pointer()
            .active(|style| style.opacity(0.85))
    } else if primary {
        pill.bg(rgb(palette.hover()))
            .text_color(rgb(palette.tertiary()))
    } else {
        // The line takes a point of the padding.
        let pill = pill
            .px(px(13.))
            .bg(rgb(palette.surface))
            .border_1()
            .border_color(rgb(palette.outline))
            .text_color(rgb(palette.ink));
        if enabled {
            let edge = palette.faded(palette.tertiary(), 0.6);
            pill.cursor_pointer()
                .hover(move |style| style.bg(rgb(palette.wash)).border_color(edge))
                .active(|style| style.bg(rgb(palette.wash)))
        } else {
            pill.opacity(0.45)
        }
    }
}

/// The quiet link: small, grey and underlined.
fn link(id: impl Into<ElementId>, label: &'static str, palette: Palette) -> Stateful<Div> {
    div()
        .id(id)
        .flex_none()
        .text_size(px(12.5))
        .line_height(px(16.))
        .font_weight(MEDIUM)
        .text_color(rgb(palette.muted))
        .underline()
        .cursor_pointer()
        .active(|style| style.opacity(0.6))
        .child(label)
}

/// An icon in the room its symbol takes: drawn `size` square, `left` of the room's edge when its
/// own margin is wider than the symbol's, and centred over the room's height.
fn mark(name: &'static str, (width, height): (f32, f32), size: f32, left: f32, color: u32) -> Div {
    div()
        .w(px(width))
        .h(px(height))
        .flex_none()
        .flex()
        .items_center()
        .child(icon(name, size, color).ml(px(left)))
}

/// What was kept, behind a mint check.
fn kept(text: impl Into<SharedString>, palette: Palette) -> Div {
    div()
        .flex()
        .items_start()
        .gap(px(8.))
        .child(mark(
            "check-circle-fill",
            (14., 14.),
            16.,
            -1.,
            palette.mint(),
        ))
        .child(words(text, 12.5, 14., palette.mint()).flex_1().min_w_0())
}

impl Ask {
    /// The card, `inner` points wide inside. `vault` when the window has one to keep the answer,
    /// and `running` while a run goes on in the chat.
    pub(super) fn render(
        &self,
        palette: Palette,
        vault: bool,
        running: bool,
        inner: f32,
        cx: &Context<BrowserWindow>,
    ) -> Div {
        let open = matches!(self.state, State::Open);
        let about = if self.question.about.is_empty() {
            "A question for you"
        } else {
            &self.question.about
        };
        let head = div()
            .flex()
            .items_center()
            .gap(px(8.))
            .child(if self.keep_private {
                mark("lock-fill", (14., 16.), 18., -2.75, palette.accent_ink())
            } else {
                mark(
                    "question-bubble",
                    (18.5, 17.),
                    18.,
                    0.,
                    palette.accent_ink(),
                )
            })
            .child(
                words(about.to_owned(), 13., 16., palette.ink)
                    .flex_1()
                    .min_w_0()
                    .truncate()
                    .font_weight(FontWeight::SEMIBOLD),
            )
            .when(self.waited && open, |head| {
                head.child(words("The run waits", 12., 15., palette.muted).flex_none())
            });
        let card = card(palette, open)
            .gap(px(10.))
            .child(head)
            .child(prose(self.question.text.clone(), palette.ink));
        match &self.state {
            State::Open => self.render_open(card, palette, vault, running, inner, cx),
            State::Answered(said) => card.child(kept(said.clone(), palette)),
            State::Skipped => card.child(words(
                "Skipped: the field is left for you on the page.",
                12.,
                15.,
                palette.tertiary(),
            )),
        }
    }

    fn render_open(
        &self,
        mut card: Div,
        palette: Palette,
        vault: bool,
        running: bool,
        inner: f32,
        cx: &Context<BrowserWindow>,
    ) -> Div {
        let id = self.card;
        if !self.question.options.is_empty() {
            let columns = ((inner + OPTION_GAP) / (OPTION_WIDTH + OPTION_GAP))
                .floor()
                .max(1.) as u16;
            // A column's width, less the pill's padding.
            let room = (inner - OPTION_GAP * f32::from(columns - 1)) / f32::from(columns) - 28.;
            card = card.child(
                div()
                    .grid()
                    .grid_cols(columns)
                    .gap(px(OPTION_GAP))
                    .children(
                        self.question
                            .options
                            .iter()
                            .enumerate()
                            .map(|(at, option)| {
                                let answer = option.clone();
                                pill(
                                    SharedString::from(format!("sid-ask-{id}-option-{at}")),
                                    option.clone(),
                                    false,
                                    30.,
                                    Some(room),
                                    true,
                                    palette,
                                )
                                .w_full()
                                .min_w_0()
                                .on_click(cx.listener(
                                    move |browser, _, _, cx| {
                                        browser.answer_ask(id, Some(answer.clone()), cx);
                                    },
                                ))
                            }),
                    ),
            );
        }
        let ready = !self.field.read(cx).text().trim().is_empty();
        let field = div()
            .flex_1()
            .min_w_0()
            .h(px(34.))
            .px(px(10.))
            .flex()
            .items_center()
            .rounded(px(10.))
            .bg(rgb(palette.surface))
            .border_1()
            .border_color(rgb(palette.outline))
            .text_size(px(13.))
            .line_height(px(16.))
            .on_action(cx.listener(move |browser, _: &Submit, _, cx| {
                browser.answer_ask(id, None, cx);
            }))
            .child(self.field.clone());
        let send = pill(
            ("sid-ask-send", id),
            "Send",
            true,
            34.,
            None,
            ready,
            palette,
        )
        .when(ready, |send| {
            send.on_click(cx.listener(move |browser, _, _, cx| browser.answer_ask(id, None, cx)))
        });
        let tick = div()
            .size(px(18.))
            .flex_none()
            .flex()
            .items_center()
            .justify_center()
            .rounded(px(5.));
        let tick = if self.keep_private {
            tick.bg(rgb(ACCENT)).child(icon("tick", 16., 0xffffff))
        } else {
            tick.bg(rgb(palette.surface))
                .border(px(1.5))
                .border_color(rgb(palette.outline))
        };
        let keep = div()
            .id(("sid-ask-keep", id))
            .flex()
            .items_center()
            .gap(px(8.))
            .cursor_pointer()
            .child(tick)
            .child(words("Keep private", 12.5, 16., palette.ink))
            .tooltip(tip(KEEP_PRIVATE_HELP, palette))
            .on_click(cx.listener(move |browser, _, _, cx| browser.keep_privately(id, cx)));
        card =
            card.child(div().flex().gap(px(6.)).child(field).child(send))
                .child(
                    div()
                        .flex()
                        .items_center()
                        .gap(px(8.))
                        .child(keep)
                        .child(div().flex_1())
                        .child(link(("sid-ask-skip", id), "Skip", palette).on_click(
                            cx.listener(move |browser, _, _, cx| browser.skip_ask(id, cx)),
                        )),
                );
        if vault {
            let footer = if running {
                "Your answer is kept in your vault, so you are not asked again."
            } else {
                "Your answer is kept in your vault, and the task goes on with it."
            };
            card = card.child(words(footer, 12., 15., palette.muted));
        }
        if !self.note.is_empty() {
            card = card
                .child(words(self.note, 12., 15., palette.amber).font_weight(FontWeight::SEMIBOLD));
        }
        card
    }
}

impl Offer {
    pub(super) fn render(&self, palette: Palette, cx: &Context<BrowserWindow>) -> Div {
        let id = self.card;
        let open = self
            .answers
            .iter()
            .any(|(_, keeping)| *keeping == Keeping::Open);
        let rows = self
            .answers
            .iter()
            .enumerate()
            .map(|(at, (proposal, keeping))| {
                let row = div()
                    .flex()
                    .flex_col()
                    .gap(px(4.))
                    .when(!proposal.title.is_empty(), |row| {
                        row.child(
                            words(proposal.title.clone(), 13., 16., palette.ink)
                                .font_weight(MEDIUM),
                        )
                    })
                    .child(words(proposal.text.clone(), 11., 14., palette.muted).line_clamp(5));
                match keeping {
                    Keeping::Open => row.child(
                        div()
                            .flex()
                            .items_center()
                            .gap(px(12.))
                            .child(
                                pill(
                                    SharedString::from(format!("sid-offer-{id}-save-{at}")),
                                    "Save",
                                    true,
                                    30.,
                                    None,
                                    true,
                                    palette,
                                )
                                .on_click(cx.listener(
                                    move |browser, _, _, cx| {
                                        browser.answer_proposal(id, at, true, cx);
                                    },
                                )),
                            )
                            .child(
                                link(
                                    SharedString::from(format!("sid-offer-{id}-skip-{at}")),
                                    "Skip",
                                    palette,
                                )
                                .on_click(cx.listener(
                                    move |browser, _, _, cx| {
                                        browser.answer_proposal(id, at, false, cx);
                                    },
                                )),
                            ),
                    ),
                    Keeping::Saved => row.child(kept("Saved to your answers", palette)),
                    Keeping::Skipped => row.child(words("Skipped", 11., 14., palette.tertiary())),
                }
            });
        card(palette, open)
            .gap(px(8.))
            .child(prose(asks::offer(self.answers.len()), palette.ink))
            .child(div().flex().flex_col().gap(px(10.)).children(rows))
    }
}

impl Fact {
    /// `vault` when the window has one to keep the answer, and `working` while a run does, when
    /// the buttons wait.
    pub(super) fn render(
        &self,
        palette: Palette,
        vault: bool,
        working: bool,
        cx: &Context<BrowserWindow>,
    ) -> Div {
        let id = self.card;
        let mut card = card(palette, !self.pressed)
            .gap(px(8.))
            .child(prose(self.question.clone(), palette.ink));
        if self.pressed {
            return card.when(!self.saved.is_empty(), |card| {
                card.child(words(self.saved.clone(), 12., 15., palette.muted))
            });
        }
        let answers = [(true, "Yes"), (false, "No")].map(|(yes, label)| {
            pill(
                SharedString::from(format!("sid-fact-{id}-{label}")),
                label,
                false,
                36.,
                None,
                !working,
                palette,
            )
            .flex_1()
            .when(!working, |button| {
                button.on_click(
                    cx.listener(move |browser, _, _, cx| browser.answer_fact(id, yes, cx)),
                )
            })
        });
        card = card.child(div().flex().gap(px(8.)).children(answers));
        if vault {
            card = card.child(words(
                "Your answer is kept in your answers for next time.",
                12.,
                15.,
                palette.muted,
            ));
        }
        card
    }
}
