//! The pieces of a mission's task that are worked on side by side.

use gpui::TestAppContext;
use sid_harness::mission::{Change, Crew, Intent, Piece, PieceId, PieceState};

use super::Stage;
use crate::LiveRequest;

const PAGE: &str = "https://rooms.example/2";

fn piece(title: &str, state: PieceState) -> Piece {
    Piece {
        title: title.into(),
        state,
        ..Piece::default()
    }
}

fn begun() -> Change {
    let pieces = (1..=7)
        .map(|at| piece(&format!("Room {at}"), PieceState::Working))
        .collect();
    let title = "The rooms of the list".into();
    Change::Crew {
        crew: Crew {
            number: 1,
            title,
            pieces,
        },
    }
}

fn goes_on(at: u32, piece: Piece) -> Change {
    let id = PieceId { crew: 1, piece: at };
    Change::Piece { id, piece }
}

#[test]
fn the_pieces_of_a_mission_are_in_the_conversation_and_open_their_pages() {
    let mut app = TestAppContext::single();
    let mut stage = Stage::open(&mut app);
    let key = stage.begin("Compare the rooms");
    stage.run_says(key, begun());
    // The person's words are the first line of the mission.
    let card = "fa-crew-1-1";
    let own = |at: u32| Some(PieceId { crew: 1, piece: at });
    let opens = |piece, page: &str| LiveRequest::OpenPiece {
        mission: key,
        piece,
        page: page.into(),
    };
    assert!(stage.shows(card) && !stage.shows(&format!("{card}-continue")));
    stage.click(&format!("{card}-piece-1"));
    assert_eq!(stage.asked(), [opens(own(2), "")]);
    // A few of them, until the person opens the list.
    assert!(!stage.shows(&format!("{card}-piece-6")));
    stage.click(&format!("{card}-all"));
    assert!(stage.shows(&format!("{card}-piece-6")));

    // One needs the person: the card asks for their word, until the mission as a whole does.
    let waits = Piece {
        waits: true,
        page: PAGE.into(),
        ..piece("Room 2", PieceState::NeedsPerson)
    };
    stage.run_says(key, goes_on(2, waits));
    stage.click(&format!("{card}-continue"));
    let word = LiveRequest::Tell {
        mission: key,
        intent: Intent::Continue,
        files: Vec::new(),
    };
    assert_eq!(stage.asked(), [word]);
    let message = "Room 2: sign in on its page.".into();
    stage.run_says(key, Change::Handoff { message });
    assert!(!stage.shows(&format!("{card}-continue")) && stage.shows("fa-continue-handoff-1"));

    // The next run counts its crews anew: the tabs are those of its own pieces.
    stage.run_says(key, Change::Resumed);
    let answer = Change::Finished {
        answered: true,
        text: "The second one.".into(),
        sources: Vec::new(),
    };
    stage.run_says(key, answer);
    let goal = "Once more".into();
    stage.run_says(key, Change::Begun { goal });
    stage.click(&format!("{card}-piece-1"));
    assert_eq!(stage.asked(), [opens(own(2), PAGE)]);
    stage.run_says(key, begun());
    stage.click(&format!("{card}-piece-1"));
    assert_eq!(stage.asked(), [opens(None, PAGE)]);
}
