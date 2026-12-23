//! The panel's side of the pieces of a task that are worked on side by side: one entry that goes on in place, what the
//! panel says of a run meanwhile, where a piece's page is, and how a chat on disk keeps them.

use std::sync::{Arc, mpsc};

use gpui::App;
use sid_harness::mission::Change;

use super::*;
use crate::{
    locale::testing::drawn_in,
    sidebar::{
        agent::Run,
        entry::tests::{begin, finished, in_a_panel, show},
        glance::{Glance, Pulse},
        saved::Kept,
    },
};

const PAGE: &str = "https://rooms.example/2";

fn piece(title: &str, state: PieceState) -> Piece {
    Piece {
        title: title.into(),
        state,
        ..Piece::default()
    }
}

fn rooms(number: u32) -> Crew {
    let state = [
        PieceState::Working,
        PieceState::Working,
        PieceState::Waiting,
    ];
    Crew {
        number,
        title: "The rooms of the list".into(),
        pieces: state.map(|state| piece("A room", state)).to_vec(),
    }
}

fn a_tab() -> TabId {
    browser_core::Tabs::default().open(PAGE.into())
}

/// The run works on `crew`, and says how far it is as the harness does.
fn crewed(sidebar: &mut Sidebar, crew: Crew, cx: &mut App) {
    show(sidebar, Change::Crew { crew }, cx);
    let status = Some("0 of 3 done · 2 at work".into());
    show(sidebar, Change::Status { status }, cx);
}

fn goes_on(sidebar: &mut Sidebar, id: (u32, u32), piece: Piece, cx: &mut App) {
    let id = PieceId {
        crew: id.0,
        piece: id.1,
    };
    show(sidebar, Change::Piece { id, piece }, cx);
}

/// The second piece needs the person, and goes on at their word.
fn waits() -> Piece {
    Piece {
        waits: true,
        said: "Sign in on its page.".into(),
        page: PAGE.into(),
        ..piece("A room", PieceState::NeedsPerson)
    }
}

/// The crews of the record, each with its place.
fn crews(sidebar: &Sidebar) -> Vec<(usize, &Crew)> {
    let entries = sidebar.transcript.iter().enumerate();
    entries
        .filter_map(|(at, entry)| match entry {
            Entry::Crew { crew, .. } => Some((at, crew)),
            _ => None,
        })
        .collect()
}

fn states(crew: &Crew) -> Vec<PieceState> {
    crew.pieces.iter().map(|piece| piece.state).collect()
}

#[test]
fn a_crew_is_one_entry_that_goes_on_in_place() {
    use PieceState::*;
    in_a_panel(|sidebar, cx| {
        begin(sidebar, cx);
        crewed(sidebar, rooms(1), cx);
        goes_on(sidebar, (1, 1), piece("A room", Done), cx);
        goes_on(sidebar, (1, 3), piece("A room", Working), cx);
        // What is of no crew there is changes nothing.
        goes_on(sidebar, (2, 1), piece("A room", Failed), cx);
        goes_on(sidebar, (1, 9), piece("A room", Failed), cx);
        let [(_, crew)] = crews(sidebar)[..] else {
            panic!("one entry");
        };
        assert_eq!(states(crew), [Done, Working, Working]);

        // The run ends: nothing goes on. The next run counts its own from 1 again, and the first stays as it ended.
        show(sidebar, finished("The first one."), cx);
        begin(sidebar, cx);
        crewed(sidebar, rooms(1), cx);
        goes_on(sidebar, (1, 2), piece("A room", Done), cx);
        let [(_, first), (_, second)] = crews(sidebar)[..] else {
            panic!("one for each run");
        };
        assert_eq!(states(first), [Done, Left, Left]);
        assert_eq!(states(second), [Working, Done, Waiting]);
    });
}

/// How far a crew is holds nothing up; a piece that waits for the person is what the run needs them for.
#[test]
fn the_panel_says_that_it_works_until_a_piece_needs_the_person() {
    in_a_panel(|sidebar, cx| {
        begin(sidebar, cx);
        let (heard, commands) = (mpsc::channel().1, mpsc::channel().0);
        let run = Run::on(a_tab(), heard, commands, Arc::default(), Default::default());
        sidebar.run = Some(run);
        crewed(sidebar, rooms(1), cx);
        assert_eq!((sidebar.held(), sidebar.pulse()), (None, Pulse::Working));
        // The box that asks from any app shows how far it is.
        let doing = "The rooms of the list: 0 of 3 done".to_owned();
        assert_eq!(sidebar.glance(0), Glance::Working(Some(doing)));

        goes_on(sidebar, (1, 2), waits(), cx);
        assert_eq!(sidebar.pulse(), Pulse::NeedsYou);
        assert_eq!(sidebar.glance(0), Glance::NeedsYou);

        // It went on. What holds the run up once the crew is over is said again.
        goes_on(sidebar, (1, 2), piece("A room", PieceState::Done), cx);
        assert_eq!(sidebar.pulse(), Pulse::Working);
        for at in [1, 3] {
            goes_on(sidebar, (1, at), piece("A room", PieceState::Done), cx);
        }
        let status = Some("The model is slow to answer".into());
        show(sidebar, Change::Status { status }, cx);
        assert_eq!(sidebar.held(), Some("The model is slow to answer"));
    });
}

#[test]
fn a_pieces_page_is_its_tab_while_the_tab_is_its_own() {
    in_a_panel(|sidebar, cx| {
        begin(sidebar, cx);
        crewed(sidebar, rooms(1), cx);
        goes_on(sidebar, (1, 2), waits(), cx);
        let tab = a_tab();
        let second = PieceId { crew: 1, piece: 2 };
        sidebar.left_open.push((second, tab));
        let at = crews(sidebar)[0].0;
        let page = PAGE.to_owned();
        assert_eq!(sidebar.page_of(at, 1), Some((Some(tab), page.clone())));
        assert_eq!(sidebar.page_of(at, 0), Some((None, String::new())));
        assert_eq!(
            (sidebar.page_of(at, 5), sidebar.page_of(0, 1)),
            (None, None)
        );
        // The next run's second piece is another one: its tab is not the first one's.
        show(sidebar, finished("The second one."), cx);
        begin(sidebar, cx);
        crewed(sidebar, rooms(1), cx);
        assert_eq!(sidebar.page_of(at, 1), Some((None, page)));
        // Another chat in the panel has none of them.
        sidebar.new_chat();
        assert!(sidebar.left_open.is_empty());
    });
}

#[test]
fn the_list_stays_open_as_its_pieces_go_on() {
    in_a_panel(|sidebar, cx| {
        begin(sidebar, cx);
        crewed(sidebar, rooms(1), cx);
        let at = crews(sidebar)[0].0;
        sidebar.open_crew(at, true);
        goes_on(sidebar, (1, 1), piece("A room", PieceState::Done), cx);
        assert!(matches!(
            sidebar.transcript[at],
            Entry::Crew { open: true, .. }
        ));
        sidebar.open_crew(at, false);
        assert!(matches!(
            sidebar.transcript[at],
            Entry::Crew { open: false, .. }
        ));
        // No crew stands there.
        sidebar.open_crew(0, true);
        sidebar.open_crew(99, true);
    });
}

/// A chat's file keeps the pieces as they stand, and an older build shows them as a line.
#[test]
fn a_chat_on_disk_keeps_the_pieces_and_none_of_them_goes_on_there() {
    use PieceState::*;
    let mut crew = rooms(1);
    crew.pieces[0].state = Done;
    crew.pieces[1] = waits();
    let kept = Entry::Crew { crew, open: true }.kept().expect("it is kept");
    let json = serde_json::to_value(&kept).unwrap();
    assert_eq!(json["t"], "activity");
    assert_eq!(json["text"], "The rooms of the list: 1 of 3 done");
    let read = |json: &serde_json::Value| {
        serde_json::from_value::<Kept>(json.clone())
            .expect("the entry opens")
            .entry()
    };
    let Entry::Crew { crew, open: false } = read(&json) else {
        panic!("a crew");
    };
    assert_eq!(states(&crew), [Done, Left, Left]);
    assert_eq!((crew.waits(), &*crew.pieces[1].page), (false, PAGE));
    // One that a later build kept in some other way is its line here, as one of this build is in an older one.
    let mut later = json.clone();
    later["crew"] = serde_json::json!({ "groups": [] });
    let mut older = json;
    older.as_object_mut().unwrap().remove("crew");
    for json in [later, older] {
        let line = read(&json);
        assert_eq!(line.line(), Some("The rooms of the list: 1 of 3 done"));
    }
    // A line of any other kind says nothing of it.
    let line = serde_json::to_string(&Entry::Activity("Scrolling".into()).kept()).unwrap();
    assert!(!line.contains("crew"), "{line}");
}

#[test]
fn the_card_and_the_log_say_all_in_the_language_of_the_screens() {
    let all = [
        (CrewSays::Done(3, 10), "3 of 10 done", "3/10개 완료"),
        (CrewSays::ShowAll(10), "Show all 10", "10개 모두 보기"),
        (CrewSays::ShowFewer, "Show fewer", "접기"),
        (CrewSays::Continue, "Continue", "계속"),
    ];
    for (what, english, korean) in all {
        assert_eq!(drawn_in(false, || says(what)).0, english);
        assert_eq!(drawn_in(true, || says(what)), (korean.to_owned(), vec![]));
    }
    let mut crew = rooms(1);
    crew.pieces[1] = waits();
    let (text, untold) = drawn_in(true, || log_text(&crew));
    assert_eq!(untold, Vec::<&str>::new());
    let lines: Vec<&str> = text.lines().collect();
    assert_eq!(lines[0], "The rooms of the list: 0/3개 완료");
    assert_eq!(
        lines[2],
        format!("    - A room · NeedsPerson · Sign in on its page. · {PAGE}")
    );
    assert_eq!(lines.len(), 4);
}
