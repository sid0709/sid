//! The card of the pieces worked on side by side, drawn in a window with no screen and pressed as the person presses it.

use std::{cell::RefCell, rc::Rc};

use gpui::{
    Bounds, Entity, Modifiers, Pixels, Render, TestAppContext, VisualTestContext, div, size,
};

use super::*;

const LONG: &str = "Reads the list of the places that are still free on the third of the month, one after the \
other, and compares what each of them asks for";

fn piece(title: &str, state: PieceState) -> Piece {
    Piece {
        title: title.into(),
        state,
        ..Piece::default()
    }
}

fn crew(pieces: Vec<Piece>) -> Crew {
    Crew {
        number: 1,
        title: "The ten rooms of the list".into(),
        pieces,
    }
}

/// So many pieces, the first `done` of them done and the next `working` at work.
fn many(of: usize, done: usize, working: usize) -> Crew {
    let state = |at| match at {
        _ if at < done => PieceState::Done,
        _ if at < done + working => PieceState::Working,
        _ => PieceState::Waiting,
    };
    crew(
        (0..of)
            .map(|at| piece(&format!("Room {at}"), state(at)))
            .collect(),
    )
}

/// The view the card is in: it keeps what is open and what was pressed.
struct Chat {
    crew: Crew,
    open: bool,
    asks_word: bool,
    pressed: Vec<CrewPress>,
    said: Rc<RefCell<Vec<CrewSays>>>,
}

impl Render for Chat {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        crate::named::begin();
        self.said.borrow_mut().clear();
        let say = |says: CrewSays| {
            self.said.borrow_mut().push(says);
            format!("{says:?}")
        };
        let card = CrewCard {
            key: "crew".into(),
            crew: &self.crew,
            open: self.open,
            asks_word: self.asks_word,
            dark: false,
        };
        // As wide as the panel's chat.
        div().w(px(356.)).child(crew_card(
            card,
            &say,
            cx,
            |chat: &mut Self, press, _, cx| {
                chat.pressed.push(press);
                if let CrewPress::Open(open) = press {
                    chat.open = open;
                }
                cx.notify();
            },
        ))
    }
}

struct Shown<'a> {
    cx: &'a mut VisualTestContext,
    chat: Entity<Chat>,
}

impl<'a> Shown<'a> {
    fn new(app: &'a mut TestAppContext, crew: Crew) -> Self {
        let (chat, cx) = app.add_window_view(|_, _| Chat {
            crew,
            open: false,
            asks_word: true,
            pressed: Vec::new(),
            said: Rc::default(),
        });
        cx.simulate_resize(size(px(420.), px(4_000.)));
        cx.run_until_parked();
        Self { cx, chat }
    }

    fn change(&mut self, change: impl FnOnce(&mut Chat)) {
        self.chat.update(self.cx, |chat, cx| {
            change(chat);
            cx.notify();
        });
        self.cx.run_until_parked();
    }

    fn at(&mut self, name: &str) -> Option<Bounds<Pixels>> {
        crate::named::has(name)
            .then(|| {
                self.cx
                    .debug_bounds(Box::leak(name.to_owned().into_boxed_str()))
            })
            .flatten()
    }

    /// What a press in the middle of this gives back.
    fn press(&mut self, name: &str) -> Vec<CrewPress> {
        let bounds = self.at(name).unwrap_or_else(|| panic!("no {name}"));
        self.cx.simulate_click(bounds.center(), Modifiers::none());
        self.cx.run_until_parked();
        let mut pressed = Vec::new();
        self.change(|chat| pressed = std::mem::take(&mut chat.pressed));
        pressed
    }

    fn says(&mut self, what: CrewSays) -> bool {
        let chat = self.chat.clone();
        self.cx
            .update(|_, cx| chat.read(cx).said.borrow().contains(&what))
    }

    /// The pieces on the screen, from the top.
    fn pieces(&mut self) -> Vec<usize> {
        let mut pieces: Vec<(Pixels, usize)> = (0..40)
            .filter_map(|at| Some((self.at(&format!("crew-piece-{at}"))?.top(), at)))
            .collect();
        pieces.sort_by(|a, b| a.0.partial_cmp(&b.0).unwrap());
        pieces.into_iter().map(|(_, at)| at).collect()
    }
}

#[test]
fn it_says_how_many_are_done_and_lists_a_few_of_them_whole() {
    let mut app = TestAppContext::single();
    let mut shown = Shown::new(&mut app, many(5, 2, 2));
    assert!(shown.says(CrewSays::Done(2, 5)));
    assert_eq!(shown.pieces(), [0, 1, 2, 3, 4]);
    // Few enough to stand there at once, and nobody is waited for.
    assert_eq!(
        (shown.at("crew-all"), shown.at("crew-continue")),
        (None, None)
    );
}

/// Of a long list the card shows first what the person has to do something for, then what is worked on, each in its place.
#[test]
fn a_long_list_is_folded_to_what_matters_now_and_opens_at_a_press() {
    let mut app = TestAppContext::single();
    let mut shown = Shown::new(&mut app, many(14, 6, 4));
    assert_eq!(
        shown.pieces(),
        [6, 7, 8, 9, 10],
        "those at work, and the next"
    );
    shown.change(|chat| chat.crew.pieces[1].state = PieceState::NeedsPerson);
    shown.change(|chat| chat.crew.pieces[4].state = PieceState::Failed);
    assert_eq!(shown.pieces(), [1, 6, 7, 8, 9]);
    shown.change(|chat| chat.crew.pieces[7].state = PieceState::Done);
    assert_eq!(shown.pieces(), [1, 4, 6, 8, 9]);
    assert!(shown.says(CrewSays::ShowAll(14)));
    assert_eq!(shown.press("crew-all"), [CrewPress::Open(true)]);
    assert_eq!(shown.pieces(), (0..14).collect::<Vec<_>>());
    assert!(shown.says(CrewSays::ShowFewer));
    assert_eq!(shown.press("crew-all"), [CrewPress::Open(false)]);
    assert_eq!(shown.pieces(), [1, 4, 6, 8, 9]);
}

#[test]
fn a_piece_that_has_a_page_shows_it_at_a_press() {
    let mut app = TestAppContext::single();
    let mut pieces = vec![
        piece("At work", PieceState::Working),
        piece("Needs the person", PieceState::NeedsPerson),
        piece("Not begun", PieceState::Waiting),
        piece("Done", PieceState::Done),
        piece("Done, on no page", PieceState::Done),
    ];
    pieces[3].page = "https://rooms.example/4".into();
    let mut shown = Shown::new(&mut app, crew(pieces));
    for (at, shows) in [(0, true), (1, true), (2, false), (3, true), (4, false)] {
        let wanted: &[CrewPress] = if shows { &[CrewPress::Show(at)] } else { &[] };
        assert_eq!(
            shown.press(&format!("crew-piece-{at}")),
            wanted,
            "piece {at}"
        );
    }
}

/// The button is there while a piece goes on at the person's word, and nothing else on the screen asks for it.
#[test]
fn the_persons_word_is_asked_for_while_a_piece_waits_for_it() {
    let mut app = TestAppContext::single();
    let mut waits = many(3, 1, 1);
    waits.pieces[2] = Piece {
        waits: true,
        said: LONG.into(),
        ..piece("Room 2", PieceState::NeedsPerson)
    };
    let mut shown = Shown::new(&mut app, waits);
    assert_eq!(shown.press("crew-continue"), [CrewPress::Continue]);
    shown.change(|chat| chat.asks_word = false);
    assert_eq!(
        shown.at("crew-continue"),
        None,
        "the run asks for it itself"
    );
    shown.change(|chat| {
        chat.asks_word = true;
        chat.crew.pieces[2].waits = false;
    });
    assert_eq!(shown.at("crew-continue"), None, "it ended so");
    shown.change(|chat| {
        chat.crew.pieces[2].waits = true;
        chat.crew.end();
    });
    assert_eq!(shown.at("crew-continue"), None, "the run is over");
}

/// Words of any length stay in the card, and only what the person is asked to do is read in more than a line.
#[test]
fn long_words_stay_in_the_card() {
    let mut app = TestAppContext::single();
    let long = |state| Piece {
        title: LONG.into(),
        said: LONG.into(),
        page: "https://rooms.example/1".into(),
        state,
        ..Piece::default()
    };
    let states = [
        PieceState::Working,
        PieceState::NeedsPerson,
        PieceState::Done,
    ];
    let mut shown = Shown::new(&mut app, crew(states.map(long).to_vec()));
    shown.change(|chat| chat.crew.title = LONG.into());
    let card = shown.at("crew").expect("the card");
    let count = shown.at("crew-count").expect("how many are done");
    assert!(count.right() <= card.right() - run::PAD);
    let mut heights = Vec::new();
    for at in 0..3 {
        let row = shown.at(&format!("crew-piece-{at}")).expect("a piece");
        assert!(row.left() > card.left() && row.right() < card.right());
        heights.push(f32::from(row.size.height));
    }
    // A title and a line under it; two lines for what the person is asked, and all of it once the list is open.
    assert_eq!(heights, [46., 64., 46.]);
    shown.change(|chat| chat.open = true);
    let row = shown
        .at("crew-piece-1")
        .expect("the piece that needs the person");
    assert!(f32::from(row.size.height) > 64.);
}

#[test]
fn how_a_crew_stands_as_a_whole() {
    use PieceState::*;
    for (states, wanted) in [
        (vec![Done, Working, Waiting], Stands::Working),
        (vec![Done, Working, NeedsPerson], Stands::Hand),
        (vec![Done, NeedsPerson, Left], Stands::Hand),
        (vec![Done, Failed, Left], Stands::Done),
        (vec![Failed, Left], Stands::Failed),
        (vec![Left, Left], Stands::Stopped),
    ] {
        let pieces = states.iter().map(|state| piece("One", *state)).collect();
        assert_eq!(stands(&crew(pieces)), wanted, "{states:?}");
    }
}

/// A segment of the bar is as long as the pieces that stand so are many.
#[test]
fn the_bar_is_as_long_as_the_pieces_are_many() {
    let mut app = TestAppContext::single();
    let mut shown = Shown::new(&mut app, many(10, 2, 3));
    let mut wide = |name: &str| f32::from(shown.at(name).expect(name).size.width);
    let widths = ["crew-bar-Done", "crew-bar-Working", "crew-bar-Waiting"].map(&mut wide);
    let room: f32 = 356. - 28. - 2. * 3.;
    for (width, pieces) in widths.into_iter().zip([2., 3., 5.]) {
        assert!((width - room * pieces / 10.).abs() < 1., "{widths:?}");
    }
}
