//! The answer a web search drafted for a fact, shown while the run checks it on its page, as the
//! reference app shows it: written as it comes, then checked, then confirmed or set aside for the
//! page's own answer.

use gpui::{Context, Div, div, prelude::*, px, rgb};

use crate::{
    lively::{ACCENT, Palette},
    locale::t,
    window::BrowserWindow,
};

use sid_harness::mission::DraftNote;

use super::{Entry, Sidebar, copy::copy_button, words::Words};

#[derive(Clone)]
pub(super) struct Draft {
    answer: String,
    url: String,
    title: String,
    state: State,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum State {
    /// The search is still writing it.
    Writing,
    /// Being checked on its page.
    Checking,
    /// The page held it.
    Confirmed,
    /// The page did not settle it; the run's own answer follows.
    Unconfirmed,
    /// The run ended before the page was checked.
    Stopped,
}

impl State {
    fn open(self) -> bool {
        matches!(self, Self::Writing | Self::Checking)
    }

    fn status(self) -> &'static str {
        match self {
            Self::Writing => t("Writing the answer…"),
            Self::Checking => t("Checking it on the page…"),
            Self::Confirmed => t("Checked on the page"),
            Self::Unconfirmed => t("Not confirmed on the page: the answer below is the page's."),
            Self::Stopped => t("Not confirmed on the page."),
        }
    }
}

impl Sidebar {
    /// Shows the note of a web search's draft, as its mission's change carries it.
    pub(super) fn show_draft(&mut self, note: &DraftNote) {
        let shown = self
            .transcript
            .iter()
            .rposition(|entry| matches!(entry, Entry::Draft(draft) if draft.state.open()));
        let draft = match note {
            DraftNote::Writing { answer } => Draft {
                answer: answer.clone(),
                url: String::new(),
                title: String::new(),
                state: State::Writing,
            },
            DraftNote::Checking { answer, url, title } => Draft {
                answer: answer.clone(),
                url: url.clone(),
                title: title.clone(),
                state: State::Checking,
            },
            DraftNote::Withdrawn => {
                if let Some(index) = shown {
                    self.transcript.remove(index);
                }
                return;
            }
            DraftNote::Settled { checked } => {
                if let Some(index) = shown
                    && let Entry::Draft(draft) = &mut self.transcript[index]
                {
                    draft.state = if *checked {
                        State::Confirmed
                    } else {
                        State::Unconfirmed
                    };
                    self.confirmed = checked.then_some(index);
                }
                return;
            }
        };
        match shown {
            Some(index) => self.transcript[index] = Entry::Draft(draft),
            None => self.append(Entry::Draft(draft)),
        }
    }

    /// A run that ended leaves no draft being checked.
    pub(super) fn settle_drafts(&mut self) {
        for entry in &mut self.transcript {
            if let Entry::Draft(draft) = entry
                && draft.state.open()
            {
                draft.state = State::Stopped;
            }
        }
        self.confirmed = None;
    }

    /// Puts the run's final answer into the draft the page confirmed, when it is still there.
    pub(super) fn confirm_draft(&mut self, index: usize, answer: &str) -> bool {
        match self.transcript.get_mut(index) {
            Some(Entry::Draft(draft)) if draft.state == State::Confirmed => {
                draft.answer = answer.to_owned();
                true
            }
            _ => false,
        }
    }
}

impl Draft {
    /// The answer as it stands: what a copy button of the card takes.
    pub(super) fn answer(&self) -> &str {
        &self.answer
    }

    /// The draft as a line of words, for a chat kept on disk and for the log.
    pub(super) fn kept_text(&self) -> String {
        let page = if self.title.is_empty() {
            self.url.clone()
        } else {
            format!("{} {}", self.title, self.url)
        };
        format!("{}: {} ({})", self.state.status(), self.answer, page.trim())
    }

    /// The draft as a card: the answer, the page it is from, and how checking it went. The page is
    /// a link only when no run is on, since going to another tab would stop it.
    pub(super) fn card(
        &self,
        index: usize,
        palette: Palette,
        link: bool,
        words: &Words,
        copied: bool,
        cx: &Context<BrowserWindow>,
    ) -> Div {
        let source = match self.title.trim() {
            "" => self.url.clone(),
            title => title.to_owned(),
        };
        let url = self.url.clone();
        palette
            .card()
            .p(px(10.))
            .flex()
            .flex_col()
            .gap(px(6.))
            .child(
                div()
                    .flex()
                    .flex_col()
                    .gap(px(4.))
                    .children(self.answer.lines().map(|line| {
                        div()
                            .min_h(px(6.))
                            .text_size(px(13.5))
                            .line_height(px(20.))
                            .child(words.text(line.to_owned()))
                    })),
            )
            .when(!url.is_empty(), |card| {
                card.child(
                    div()
                        .id(("sid-draft-source", index))
                        .truncate()
                        .text_size(px(12.))
                        .text_color(rgb(ACCENT))
                        .child(source)
                        .when(link, |source| {
                            source.cursor_pointer().on_click(cx.listener(
                                move |browser, _, window, cx| {
                                    browser.open_url(url.clone(), true, window, cx)
                                },
                            ))
                        }),
                )
            })
            .child(
                div()
                    .flex()
                    .items_center()
                    .justify_between()
                    .gap(px(8.))
                    .child(
                        div()
                            .min_w_0()
                            .text_size(px(11.5))
                            .text_color(rgb(palette.muted))
                            .child(self.state.status()),
                    )
                    .child(copy_button(index, copied, palette, cx)),
            )
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn what_a_drafted_answer_says_is_what_its_copy_button_takes() {
        let entry = Entry::Draft(Draft {
            answer: "Busan is 325 km from Seoul.\nBy KTX it is about 2.5 hours.".into(),
            url: "https://example.org/ktx".into(),
            title: "KTX".into(),
            state: State::Confirmed,
        });
        assert_eq!(
            entry.copyable(),
            Some("Busan is 325 km from Seoul.\nBy KTX it is about 2.5 hours.")
        );
    }
}
