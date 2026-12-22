//! The card drawn in a window with no screen, and pressed as the person presses it. The test plays the panel: it groups
//! the record, says the card's words as they are named here, and keeps what the person opened.

mod folds;

use std::{cell::RefCell, rc::Rc};

use gpui::{
    Bounds, Context, Entity, Modifiers, Pixels, Render, TestAppContext, VisualTestContext, Window,
    div, prelude::*, px, size,
};
use sid_harness::{
    milestones::State,
    mission::{How, board::Stage},
};

use super::{marks::Mark, *};

const GOAL: Line<'_> = Line::Person("Find a desk lamp under $80");
const LOOK: Line<'_> = Line::Start("Looking at the current tab");
const UNDERSTOOD: Line<'_> = Line::Understood {
    text: "Compare desk lamps under $80 and name the best",
    detail: "Starting at https://lamps.example/\nDone when the best is named",
};
const ANSWER: Line<'_> = Line::Reply("The second lamp is the best of the three.");

fn ended(how: How) -> Line<'static> {
    Line::Ended {
        how,
        millis: 83_400,
        cost: 0.125,
        stages: &[],
    }
}

/// A panel with one run in its chat.
struct Panel {
    lines: Vec<Line<'static>>,
    /// How the run stands while it is on, with whether its tab can be taken over and is out of sight.
    on: Option<(Stands, bool, bool)>,
    stages: &'static [Stage],
    held: Option<&'static str>,
    open: Open,
    pressed: Vec<Press>,
    /// The run's words and the entries of the record, as the last frame asked for them.
    asked: Rc<RefCell<Vec<String>>>,
    /// What the card said in the last frame.
    said: Rc<RefCell<Vec<String>>>,
}

impl Render for Panel {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        crate::named::begin();
        self.asked.borrow_mut().clear();
        self.said.borrow_mut().clear();
        let on = self.on.map(|(stands, ..)| On {
            stages: self.stages,
            waits: stands != Stands::Working,
        });
        let card = blocks(&self.lines, on)
            .into_iter()
            .find_map(|block| match block {
                Block::Run(card) => Some(card),
                _ => None,
            });
        let words = |words: &str| {
            self.asked.borrow_mut().push(words.to_owned());
            div().child(words.to_owned())
        };
        let entry = |at: usize| {
            self.asked.borrow_mut().push(format!("entry {at}"));
            div().child("An entry").into_any_element()
        };
        let say = |says: Says<'_>| {
            self.said.borrow_mut().push(format!("{says:?}"));
            format!("{says:?}")
        };
        let draw = Draw {
            words: &words,
            entry: &entry,
            say: &say,
        };
        let live = self.on.map(|(stands, can_take_over, behind)| Live {
            stands,
            held: self.held,
            site: None,
            can_take_over,
            behind,
        });
        let took = match self.on {
            Some(_) => "0:42",
            None => "Took 1m 23s",
        };
        // As wide as the panel's chat.
        div().w(px(356.)).children(card.map(|card| {
            let card = Card {
                key: card.request,
                run: &card,
                open: self.open,
                live,
                took: Some(div().child(took).into_any_element()),
                dark: false,
            };
            run_card(card, &draw, cx, |panel: &mut Self, press, _, cx| {
                panel.pressed.push(press);
                if let Press::Open(open) = press {
                    panel.open = open;
                }
                cx.notify();
            })
        }))
    }
}

struct Shown<'a> {
    cx: &'a mut VisualTestContext,
    panel: Entity<Panel>,
}

impl<'a> Shown<'a> {
    fn new(
        app: &'a mut TestAppContext,
        lines: &[Line<'static>],
        on: Option<(Stands, bool, bool)>,
    ) -> Self {
        let lines = lines.to_vec();
        let (panel, cx) = app.add_window_view(|_, _| Panel {
            lines,
            on,
            stages: &[],
            held: None,
            open: Open::default(),
            pressed: Vec::new(),
            asked: Rc::default(),
            said: Rc::default(),
        });
        // Tall enough for all of a run that is open: nothing scrolls here.
        cx.simulate_resize(size(px(420.), px(9_000.)));
        cx.run_until_parked();
        Self { cx, panel }
    }

    /// The panel after `change`.
    fn change(&mut self, change: impl FnOnce(&mut Panel)) {
        self.panel.update(self.cx, |panel, cx| {
            change(panel);
            cx.notify();
        });
        self.cx.run_until_parked();
    }

    fn at(&mut self, name: &str) -> Option<Bounds<Pixels>> {
        let name = format!("run-0{name}");
        crate::named::has(&name)
            .then(|| self.cx.debug_bounds(Box::leak(name.into_boxed_str())))
            .flatten()
    }

    fn press(&mut self, name: &str) {
        let bounds = self.at(name).unwrap_or_else(|| panic!("no {name}"));
        self.cx.simulate_click(bounds.center(), Modifiers::none());
        self.cx.run_until_parked();
    }

    /// The run's words on the screen, from the top.
    fn asked(&mut self) -> Vec<String> {
        let panel = self.panel.clone();
        self.cx
            .update(|_, cx| panel.read(cx).asked.borrow().clone())
    }

    fn says(&mut self, what: Says<'_>) -> bool {
        let what = format!("{what:?}");
        let panel = self.panel.clone();
        self.cx
            .update(|_, cx| panel.read(cx).said.borrow().contains(&what))
    }

    /// How many steps are on the screen.
    fn steps(&mut self) -> usize {
        (0..3_000)
            .filter(|at| crate::named::has(&format!("run-0-step-{at}")))
            .count()
    }
}

/// The run of a request, at work.
fn at_work() -> Vec<Line<'static>> {
    vec![
        GOAL,
        LOOK,
        UNDERSTOOD,
        Line::Said("Opening the list of lamps"),
        Line::Did("Opening a page"),
        Line::Said("Reading the first lamp"),
        Line::Did("Scrolling"),
    ]
}

fn over(how: How) -> Vec<Line<'static>> {
    let mut lines = at_work();
    lines.extend([ANSWER, ended(how)]);
    lines
}

const ACTS: [Act; 6] = [
    Act::TakeOver,
    Act::GiveBack,
    Act::Continue,
    Act::Stop,
    Act::ShowTab,
    Act::Watch,
];

#[test]
fn each_button_is_there_when_it_can_be_pressed_and_gives_back_its_own_press_once() {
    use Act::*;
    let states: [(Stands, bool, bool, &[Act]); 9] = [
        (Stands::Working, true, false, &[TakeOver, Stop, Watch]),
        (
            Stands::Working,
            true,
            true,
            &[TakeOver, Stop, ShowTab, Watch],
        ),
        (Stands::Working, false, false, &[Stop, Watch]),
        (Stands::Answer, false, false, &[Stop]),
        // It asked, and works on what does not depend on the answer.
        (Stands::Answer, true, false, &[TakeOver, Stop]),
        (Stands::Leave, false, true, &[Stop, ShowTab]),
        (Stands::Hand, false, false, &[Continue, Stop]),
        (Stands::Hand, false, true, &[Continue, Stop, ShowTab]),
        (Stands::Taken, false, false, &[GiveBack, Stop]),
    ];
    let mut app = TestAppContext::single();
    let mut shown = Shown::new(&mut app, &at_work(), None);
    for (stands, can_take_over, behind, wanted) in states {
        shown.change(|panel| panel.on = Some((stands, can_take_over, behind)));
        let there: Vec<Act> = ACTS
            .into_iter()
            .filter(|act| shown.at(&format!("-{act:?}")).is_some())
            .collect();
        assert_eq!(there.len(), wanted.len(), "{stands:?}: {there:?}");
        let mut right = px(0.);
        let mut top = px(0.);
        for act in wanted {
            // They stand in this order, from the left, on as many lines as they need.
            let bounds = shown.at(&format!("-{act:?}")).expect("a button");
            assert!(bounds.top() > top || bounds.left() > right, "{act:?}");
            (top, right) = (bounds.top(), bounds.right());
            shown.press(&format!("-{act:?}"));
            let mut pressed = Vec::new();
            shown.change(|panel| pressed = std::mem::take(&mut panel.pressed));
            assert_eq!(pressed, [Press::Act(*act)], "{stands:?}");
        }
    }
    // A run that is over has none.
    for how in [How::Done, How::Failed, How::Stopped] {
        shown.change(|panel| {
            panel.on = None;
            panel.lines = over(how);
        });
        for act in ACTS {
            assert_eq!(shown.at(&format!("-{act:?}")), None, "{how:?}");
        }
    }
}

#[test]
fn the_status_says_how_the_run_stands() {
    let mut app = TestAppContext::single();
    let mut shown = Shown::new(&mut app, &at_work(), None);
    for stands in [
        Stands::Working,
        Stands::Answer,
        Stands::Leave,
        Stands::Hand,
        Stands::Taken,
    ] {
        shown.change(|panel| panel.on = Some((stands, false, false)));
        assert!(shown.says(Says::Stands(stands)), "{stands:?}");
    }
    for (how, stands) in [
        (How::Done, Stands::Done),
        (How::Failed, Stands::Failed),
        (How::Stopped, Stands::Stopped),
    ] {
        shown.change(|panel| {
            panel.on = None;
            panel.lines = over(how);
        });
        assert!(shown.says(Says::Stands(stands)), "{how:?}");
    }
    // Sid was closed in the middle of it.
    shown.change(|panel| panel.lines = at_work());
    assert!(shown.says(Says::Stands(Stands::Stopped)));
    // A run of a chat kept before its end was says nothing of it.
    shown.change(|panel| panel.lines = vec![GOAL, LOOK, Line::Plain("Opening a page"), ANSWER]);
    assert!(shown.at("").is_some());
    assert_eq!(shown.at("-status"), None);
}

#[test]
fn what_the_run_does_now_or_is_held_up_by_stands_under_the_step_it_is_at() {
    let mut app = TestAppContext::single();
    let mut shown = Shown::new(&mut app, &at_work(), Some((Stands::Working, true, false)));
    let title = "Compare desk lamps under $80 and name the best";
    assert_eq!(
        shown.asked(),
        [
            title,
            "Opening the list of lamps",
            "Reading the first lamp",
            "Scrolling"
        ]
    );
    shown.change(|panel| panel.held = Some("The model is slow to answer"));
    let asked = shown.asked();
    assert_eq!(
        asked[2..],
        ["Reading the first lamp", "The model is slow to answer"]
    );
    // Before it says what it does, what it does is the step.
    shown.change(|panel| {
        panel.held = None;
        panel.lines = vec![GOAL, LOOK, UNDERSTOOD, Line::Did("Opening a page")];
    });
    assert_eq!(shown.asked(), [title, "Opening a page"]);
    assert_eq!(shown.steps(), 1);
}

fn stage(title: &str, state: State) -> Stage {
    Stage {
        title: title.into(),
        state,
    }
}

/// Stages that outlive the panel of a test.
fn plan(states: [State; 3]) -> &'static [Stage] {
    let titles = ["Find lamps", "Compare them", "Name the best"];
    let stages = titles.iter().zip(states);
    let stages: Vec<Stage> = stages.map(|(title, state)| stage(title, state)).collect();
    Box::leak(stages.into_boxed_slice())
}

#[test]
fn a_run_with_a_plan_has_its_stages_for_steps_and_says_which_it_is_at() {
    use State::{Done, Failed, Now, Waiting};
    let mut app = TestAppContext::single();
    let mut shown = Shown::new(&mut app, &at_work(), Some((Stands::Working, true, false)));
    shown.change(|panel| panel.stages = plan([Done, Now, Waiting]));
    // What it said last and what it does now are under the stage it is at.
    let asked = shown.asked();
    assert_eq!(
        asked[1..],
        [
            "Find lamps",
            "Compare them",
            "Reading the first lamp",
            "Scrolling",
            "Name the best"
        ]
    );
    assert!(shown.says(Says::Stage(2, 3)));
    // Waiting for the person says so and not how far the plan is.
    shown.change(|panel| panel.on = Some((Stands::Leave, false, false)));
    assert!(shown.says(Says::Stands(Stands::Leave)) && !shown.says(Says::Stage(2, 3)));
    // At a stage that is not one of the page's, what it said last is a step before those to come.
    shown.change(|panel| {
        panel.on = Some((Stands::Working, true, false));
        panel.stages = plan([Done, Failed, Waiting]);
    });
    assert_eq!(shown.asked()[3..5], ["Reading the first lamp", "Scrolling"]);
    assert_eq!(shown.steps(), 4);
    // Every stage is done and the run writes its answer: there is no fourth of three.
    shown.change(|panel| panel.stages = plan([Done, Done, Done]));
    assert!(shown.says(Says::Stage(3, 3)));
}

#[test]
fn the_marks_say_how_each_step_went() {
    let steps = vec![
        Line::Said("Opening the list of lamps"),
        Line::Said("Reading the first lamp"),
    ];
    let marks = |stands: Stands, stages: &[Stage]| -> Vec<Mark> {
        let lines = [&[GOAL, LOOK][..], &steps].concat();
        let on = On {
            stages,
            waits: false,
        };
        let blocks = blocks(&lines, Some(on));
        let Block::Run(run) = &blocks[1] else {
            panic!("a card");
        };
        let rows = super::steps::rows(run, stands, None);
        rows.iter().map(|row| row.mark).collect()
    };
    use Mark::*;
    for (stands, last) in [
        (Stands::Working, Now),
        (Stands::Answer, Waiting),
        (Stands::Leave, Waiting),
        (Stands::Hand, Waiting),
        (Stands::Taken, Held),
        (Stands::Done, Done),
        (Stands::Over, Done),
        (Stands::Stopped, Stopped),
        (Stands::Failed, Failed),
    ] {
        assert_eq!(marks(stands, &[]), [Done, last], "{stands:?}");
        let stages = plan([State::Done, State::Now, State::Waiting]);
        assert_eq!(marks(stands, stages), [Done, last, ToCome], "{stands:?}");
    }
    let stages = plan([State::Done, State::Failed, State::Now]);
    assert_eq!(marks(Stands::Done, stages), [Done, Failed, Done]);
}

#[test]
fn the_parts_of_the_card_stand_where_the_canvas_has_them() {
    let mut app = TestAppContext::single();
    let mut shown = Shown::new(&mut app, &at_work(), Some((Stands::Working, true, false)));
    let card = shown.at("").expect("the card");
    assert_eq!(card.size.width, px(356.));
    let inside = |bounds: Bounds<Pixels>| {
        bounds.left() >= card.left() + px(6.)
            && bounds.right() <= card.right() - px(14.)
            && bounds.top() >= card.top() + px(14.)
            && bounds.bottom() <= card.bottom() - px(14.)
    };
    // The status is at the right of the title's first line, and the steps are under both.
    let status = shown.at("-status").expect("a status");
    assert_eq!((status.right(), status.top()), (px(342.), px(14.)));
    assert_eq!(status.size.height, px(22.));
    let (first, last) = (shown.at("-step-0").unwrap(), shown.at("-step-1").unwrap());
    assert!(first.top() >= status.bottom());
    assert_eq!(last.top() - first.bottom(), px(9.));
    assert_eq!((first.left(), first.right()), (px(14.), px(342.)));
    // The folds, then the buttons at the foot, 6 between two.
    let record = shown.at("-record").expect("a fold");
    assert_eq!((record.left(), record.size.height), (px(6.), px(26.)));
    let (over, stop) = (shown.at("-TakeOver").unwrap(), shown.at("-Stop").unwrap());
    assert_eq!((over.left(), over.size.height), (px(14.), px(30.)));
    assert!(over.top() >= record.bottom());
    for part in [status, first, last, record, over, stop] {
        assert!(inside(part), "{part:?} in {card:?}");
    }
}

/// What a run understood is the agent's own sentence, longer than a title.
#[test]
fn a_long_title_takes_two_lines_until_the_card_is_open() {
    let mut app = TestAppContext::single();
    let mut shown = Shown::new(&mut app, &at_work(), Some((Stands::Working, true, false)));
    let words: &'static str = Box::leak("Compare the lamps of three shops ".repeat(8).into());
    shown.change(|panel| {
        panel.lines[2] = Line::Understood {
            text: words,
            detail: "",
        };
        panel.lines[3] = Line::Said(words);
        panel.lines[5] = Line::Said(words);
        panel.lines.insert(5, Line::Said("Reading the first lamp"));
    });
    let mut tall = |name: &str| shown.at(name).expect("drawn").size.height;
    assert_eq!(tall("-title"), px(40.));
    // Of the steps only the one it is at is whole.
    assert_eq!(tall("-step-0"), px(40.));
    assert!(tall("-step-2") > px(80.));
    shown.press("-record");
    assert!(shown.at("-title").expect("drawn").size.height > px(80.));
    shown.press("-record");
    assert_eq!(shown.at("-title").expect("drawn").size.height, px(40.));
    // Steps that the person opened are whole, and so is the title over them.
    shown.change(|panel| {
        panel.on = None;
        panel.lines.extend([ANSWER, ended(How::Done)]);
    });
    assert_eq!(shown.at("-title").expect("drawn").size.height, px(40.));
    shown.press("-steps");
    let mut tall = |name: &str| shown.at(name).expect("drawn").size.height;
    assert!(tall("-title") > px(80.) && tall("-step-0") > px(80.));
}
