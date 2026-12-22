//! The pieces of a mission's task that are worked on side by side: the card the panel draws (`run_card::crew_card`), with
//! what a press on it asks of the window.

use gpui::{Context, Div, prelude::*, px};
use sid_harness::mission::{Crew, Intent, Line, PieceId};

use crate::{
    AgentHome,
    home::Shown,
    run_card::{CrewCard, CrewPress, CrewSays, crew_card},
    theme::SfTheme,
};

/// The card of `crew`, the line `at` of the mission.
pub(super) fn render(
    home: &AgentHome,
    mission: &Shown,
    at: usize,
    crew: &Crew,
    theme: SfTheme,
    cx: &Context<AgentHome>,
) -> Div {
    let key = mission.key;
    // Each run counts its crews anew: only the last one of a number has the tabs of its pieces.
    let has_tabs = !mission.snapshot.lines[at + 1..]
        .iter()
        .any(|line| matches!(line, Line::Crew { crew: later } if later.number == crew.number));
    let number = crew.number;
    let pages: Vec<String> = crew.pieces.iter().map(|piece| piece.page.clone()).collect();
    let card = CrewCard {
        key: format!("fa-crew-{key}-{at}"),
        crew,
        open: home.open_crews.contains(&(key, at)),
        // Once nothing goes on without the person the mission itself asks for it.
        asks_word: !mission.card.can_continue,
        dark: theme.dark,
    };
    // Under Sid's words, as what he shows stands there.
    crew_card(card, &says, cx, move |home, press, _, cx| match press {
        CrewPress::Open(open) => home.open_crew(key, at, open, cx),
        CrewPress::Continue => home.intend(key, Intent::Continue, cx),
        CrewPress::Show(piece) => {
            let id = PieceId {
                crew: number,
                piece: piece as u32 + 1,
            };
            home.open_piece(key, has_tabs.then_some(id), pages[piece].clone(), cx);
        }
    })
    .ml(px(32.))
}

fn says(says: CrewSays) -> String {
    match says {
        CrewSays::Done(done, of) => format!("{done} of {of} done"),
        CrewSays::ShowAll(of) => format!("Show all {of}"),
        CrewSays::ShowFewer => "Show fewer".to_owned(),
        CrewSays::Continue => "Continue".to_owned(),
    }
}
