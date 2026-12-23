//! The files of a chat in its record: those the person handed over, small and at the right as their words are, and those a
//! run made, each on a card with what can be done with it. The cards are those of Full Agent (`agent_home::files`).

use std::time::{Duration, Instant};

use agent_home::files::{FileCard, Press, Told, file_card, small_card};
use design_tokens::{Tokens, agent, file::small};
use gpui::{Context, Div, Window, div, prelude::*, relative};
use sid_harness::mission::MadeFile;

use super::{super::Sidebar, says::says};
use crate::chrome::KeepsPress;

/// How long a card says what came of a press on it.
const SHOWN: Duration = Duration::from_millis(1800);

/// What came of the last press on a file's card, and when it was pressed.
pub(in crate::sidebar) struct Said {
    of: std::path::PathBuf,
    told: Told,
    pub(super) at: Instant,
}

impl Sidebar {
    /// The card of this file says for a moment what came of a press on it.
    pub(super) fn tell_of_file(&mut self, file: &MadeFile, told: Told) {
        self.said_of_file = Some(Said {
            of: file.path.clone(),
            told,
            at: Instant::now(),
        });
    }

    pub(in crate::sidebar) fn told_of_file(&self, file: &MadeFile) -> Option<Told> {
        let said = self.said_of_file.as_ref()?;
        (said.of == file.path && said.at.elapsed() < SHOWN).then_some(said.told)
    }

    /// Takes the word back once it has been said long enough. Whether the panel is to be drawn again for it.
    pub(in crate::sidebar) fn expire_told(&mut self) -> bool {
        let said = self.said_of_file.as_ref();
        let over = said.is_some_and(|said| said.at.elapsed() >= SHOWN);
        if over {
            self.said_of_file = None;
        }
        over
    }
}

/// The files that went with a message, over its words. A press on one opens it.
pub(in crate::sidebar) fn given<V: 'static>(
    at: usize,
    files: &[MadeFile],
    dark: bool,
    cx: &Context<V>,
    act: impl Fn(&mut V, &MadeFile, Press, &mut Window, &mut Context<V>) + Clone + 'static,
) -> Div {
    let edge = Tokens::of(dark).hairline_strong;
    let cards = files.iter().enumerate().map(|(nth, file)| {
        let card = small_card(format!("sid-given-{at}-{nth}"), file, dark, says).keeps_press();
        // One that is gone has nothing to open.
        card.when(!file.path.as_os_str().is_empty(), |card| {
            let (file, act) = (file.clone(), act.clone());
            card.cursor_pointer()
                .hover(move |style| style.border_color(edge))
                .on_click(cx.listener(move |view, _, window, cx| {
                    act(view, &file, Press::Open, window, cx);
                }))
        })
    });
    div().w_full().flex().justify_end().child(
        div()
            .max_w(relative(agent::BUBBLE_MAX))
            .flex()
            .flex_wrap()
            .justify_end()
            .gap(small::BETWEEN)
            .children(cards),
    )
}

/// The card of a file a run made. `told`: what came of a press on it a moment ago.
pub(in crate::sidebar) fn made<V: 'static>(
    at: usize,
    file: &MadeFile,
    told: Option<Told>,
    dark: bool,
    cx: &Context<V>,
    act: impl Fn(&mut V, &MadeFile, Press, &mut Window, &mut Context<V>) + 'static,
) -> Div {
    let card = FileCard {
        key: format!("sid-file-{at}"),
        file,
        told,
        dark,
    };
    let of = file.clone();
    let press = move |view: &mut V, press, window: &mut Window, cx: &mut Context<V>| {
        act(view, &of, press, window, cx);
    };
    div().child(file_card(card, says, cx, press).keeps_press())
}
