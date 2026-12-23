//! The cards drawn in a window with no screen, and pressed as the person presses them. The test plays the view: it says the
//! cards' words as they are named here, and keeps what was pressed.

mod boxes;

use std::{cell::Cell, path::PathBuf};

use gpui::{
    AppContext as _, Bounds, Context, Entity, Modifiers, Pixels, Render, TestAppContext,
    VisualTestContext, Window, div, prelude::*, px, size,
};
use sid_harness::mission::MadeFile;

use super::*;

/// Words that stand for the person's: what is said, as it is named here.
fn said(says: Says<'_>) -> String {
    match says {
        Says::Kind(kind) => kind.to_owned(),
        says => format!("{says:?}"),
    }
}

/// A view with a box, and with cards of files a run made.
struct View {
    /// The box's files, for the tests of it.
    tray: Entity<Tray>,
    cards: Vec<MadeFile>,
    told: Option<Told>,
    width: f32,
    pressed: Vec<(usize, Press)>,
    dark: bool,
    /// How many presses reached the box around the files.
    box_presses: Cell<usize>,
}

impl Render for View {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        crate::named::begin();
        let cards = self.cards.iter().enumerate().map(|(at, file)| {
            let card = FileCard {
                key: format!("made-{at}"),
                file,
                told: self.told.filter(|_| at == 0),
                dark: self.dark,
            };
            file_card(card, said, cx, move |view: &mut Self, press, _, cx| {
                view.pressed.push((at, press));
                cx.notify();
            })
        });
        div()
            .w(px(self.width))
            .flex()
            .flex_col()
            .gap(px(8.))
            .children(cards)
            .child(
                div()
                    .id("box")
                    .debug_selector(|| "box".into())
                    .w_full()
                    .on_click(cx.listener(|view, _, _, _| {
                        view.box_presses.set(view.box_presses.get() + 1);
                    }))
                    .children(tray(&self.tray, self.dark, said, cx)),
            )
    }
}

struct Shown<'a> {
    cx: &'a mut VisualTestContext,
    view: Entity<View>,
}

impl<'a> Shown<'a> {
    fn new(app: &'a mut TestAppContext, width: f32, cards: Vec<MadeFile>) -> Self {
        let (view, cx) = app.add_window_view(|_, cx| {
            let tray = cx.new(|_| Tray::default());
            cx.observe(&tray, |_, _, cx| cx.notify()).detach();
            View {
                tray,
                cards,
                told: None,
                width,
                pressed: Vec::new(),
                dark: false,
                box_presses: Cell::default(),
            }
        });
        cx.simulate_resize(size(px(800.), px(2_000.)));
        cx.run_until_parked();
        Self { cx, view }
    }

    fn change(&mut self, change: impl FnOnce(&mut View)) {
        self.view.update(self.cx, |view, cx| {
            change(view);
            cx.notify();
        });
        self.cx.run_until_parked();
    }

    fn at(&mut self, name: &str) -> Bounds<Pixels> {
        let known: &'static str = Box::leak(name.to_owned().into_boxed_str());
        assert!(crate::named::has(name), "nothing named {name} is drawn");
        self.cx.debug_bounds(known).expect("drawn")
    }

    /// The left, the top, the width and the height of an element.
    fn measured(&mut self, name: &str) -> [f32; 4] {
        let at = self.at(name);
        [at.origin.x, at.origin.y, at.size.width, at.size.height].map(f32::from)
    }

    fn press(&mut self, name: &str) {
        let middle = self.at(name).center();
        self.cx.simulate_click(middle, Modifiers::none());
        self.cx.run_until_parked();
    }

    fn pressed(&mut self) -> Vec<(usize, Press)> {
        self.view
            .update(self.cx, |view, _| std::mem::take(&mut view.pressed))
    }
}

fn made(name: &str, media: &str, called: &str) -> MadeFile {
    MadeFile {
        name: name.into(),
        path: PathBuf::from("/files").join(name),
        called: called.into(),
        media: media.into(),
        bytes: 84_231,
        note: String::new(),
    }
}

#[gpui::test]
fn a_card_opens_its_file_and_its_buttons_do_only_what_they_say(app: &mut TestAppContext) {
    let files = vec![
        made("lamps of the year.pdf", "application/pdf", "PDF"),
        made("prices.csv", "text/csv", "table"),
    ];
    let mut shown = Shown::new(app, 356., files);
    shown.press("made-0-words");
    assert_eq!(shown.pressed(), [(0, Press::Open)]);
    // The buttons lie on the card: a press on one is not a press on the card too.
    shown.press("made-1-Reveal");
    assert_eq!(shown.pressed(), [(1, Press::Reveal)]);
    shown.press("made-1-Save");
    assert_eq!(shown.pressed(), [(1, Press::Save)]);
}

#[gpui::test]
fn a_file_that_went_can_only_be_read_about(app: &mut TestAppContext) {
    let mut gone = made("lamps.pdf", "application/pdf", "PDF");
    gone.path = PathBuf::new();
    let mut shown = Shown::new(app, 356., vec![gone]);
    assert!(!crate::named::has("made-0-Reveal") && !crate::named::has("made-0-Save"));
    shown.press("made-0-words");
    assert!(shown.pressed().is_empty(), "nothing is there to open");
}

#[gpui::test]
fn the_card_keeps_its_measures_and_what_is_in_it_keeps_inside(app: &mut TestAppContext) {
    let mut long = made(
        "a very long name of a table with the prices of every lamp there is in the shop.xlsx",
        "application/vnd.openxmlformats-officedocument.spreadsheetml.sheet",
        "Excel workbook",
    );
    let short = made("a.pdf", "application/pdf", "PDF");
    let mut noted = short.clone();
    noted.note = "The three lamps side by side, with what each costs, where it is sold, how bright it is, what the \
        people who bought it say of it, and which of them is the best for a small desk"
        .into();
    long.bytes = 1_234_567_890;
    // The narrowest panel leaves its chat 224, the usual one 328, the Full Agent's 392.
    for width in [224., 328., 392.] {
        for dark in [false, true] {
            let mut app = app.new_app();
            let files = vec![short.clone(), long.clone(), noted.clone()];
            let mut shown = Shown::new(&mut app, width, files);
            shown.change(|view| view.dark = dark);
            // 10 over and under the tile of 38, with the line round it.
            assert_eq!(shown.measured("made-0"), [0., 0., width, 60.]);
            assert_eq!(shown.measured("made-1"), [0., 68., width, 60.]);
            let [_, top, wide, high] = shown.measured("made-2");
            assert_eq!((top, wide), (136., width));
            assert!((high - 60. - 34.).abs() < 0.6, "two lines of note: {high}");
            for at in 0..3 {
                let card = shown.at(&format!("made-{at}"));
                for part in ["words", "Reveal", "Save"] {
                    let part = shown.at(&format!("made-{at}-{part}"));
                    assert!(
                        card.contains(&part.origin) && part.right() <= card.right() - px(12.),
                        "{part:?} of card {at} in {card:?}"
                    );
                }
                let words = shown.at(&format!("made-{at}-words"));
                let first = shown.at(&format!("made-{at}-Reveal"));
                assert!(
                    words.right() <= first.left(),
                    "the words end before the buttons"
                );
            }
        }
    }
}

#[gpui::test]
fn what_came_of_a_press_is_said_in_place_of_what_the_file_is(app: &mut TestAppContext) {
    let mut shown = Shown::new(app, 356., vec![made("a.pdf", "application/pdf", "PDF")]);
    for told in [Told::Saved, Told::NotSaved, Told::NotOpened, Told::Gone] {
        shown.change(|view| view.told = Some(told));
        assert_eq!(
            shown.measured("made-0"),
            [0., 0., 356., 60.],
            "the card does not move for {told:?}"
        );
    }
}

#[test]
fn what_the_file_is_begins_with_a_capital_and_says_how_large_it_is() {
    let mut page = made("a.html", "text/html", "web page");
    assert_eq!(super::card::kind(&page, said), "Web page · 84 KB");
    page.called = "PDF".into();
    page.bytes = 12;
    assert_eq!(super::card::kind(&page, said), "PDF · 12 B");
}
