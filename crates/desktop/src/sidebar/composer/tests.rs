mod files;

use agent_home::Participation;
use gpui::{
    Entity, Modifiers, MouseButton, MouseDownEvent, MouseUpEvent, TestAppContext, VisualTestContext,
};
use sid_harness::{
    mission::{AskId, Change},
    run::Question,
};

use super::*;
use crate::{
    address_bar::AddressBar,
    lively::LIGHT,
    locale::testing::drawn_in,
    sidebar::{
        entry::tests::{begin, in_a_panel, show},
        view::stage::{Stage, measured, place, press, staged},
    },
};

#[test]
fn a_tab_and_a_model_are_named_shortly() {
    assert_eq!(
        site_name("https://www.example.com/a?b"),
        Some("example.com".into())
    );
    assert_eq!(
        site_name("http://127.0.0.1:8000/"),
        Some("127.0.0.1".into())
    );
    assert_eq!(site_name("sid://settings/agent"), None);
    assert_eq!(site_name("sid:newtab"), None);
    assert_eq!(short_name("openai/gpt-6-luna"), "gpt-6-luna");
    assert_eq!(short_name("typed/"), "typed");
    assert_eq!(short_name("bare"), "bare");
}

#[test]
fn what_the_controls_say_is_told_in_korean() {
    let (said, missing) = crate::locale::testing::drawn_in(true, || {
        ([BLIND, ASKS, DECIDES, READS].map(t), model_help(None, None))
    });
    assert!(missing.is_empty(), "no Korean for {missing:?}");
    let korean = |text: &str| {
        text.chars()
            .any(|letter| ('\u{ac00}'..='\u{d7a3}').contains(&letter))
    };
    assert!(said.0.into_iter().all(korean) && korean(&said.1));
}

#[test]
fn the_model_button_names_a_price_per_token_except_on_a_plan() {
    let model = CatalogModel {
        id: "openai/gpt-6-luna".into(),
        short_price: "$0.10 in · $0.50 out".into(),
        ..CatalogModel::default()
    };
    assert!(
        model_help(Some(&model), None).contains("It costs $0.10 in · $0.50 out per 1M tokens.")
    );
    // A plan is not paid for by the token, and what it runs is not the model of the list that was named.
    let on_a_plan = model_help(Some(&model), Some(Subscription::Claude));
    assert!(
        on_a_plan.contains("no price per token") && !on_a_plan.contains("It costs"),
        "{on_a_plan}"
    );
    assert!(model_help(None, Some(Subscription::Claude)).contains("no price per token"));
}

/// How the composer of a test stands.
#[derive(Clone)]
struct Case {
    typed: &'static str,
    /// A run is on, and the chat shows its card.
    on: bool,
    card: bool,
    part: Participation,
    listens: Option<bool>,
    open: Option<Popup>,
    status: bool,
}

/// With nothing on and nothing typed, in the window of a person who can dictate.
const IDLE_CASE: Case = Case {
    typed: "",
    on: false,
    card: false,
    part: Participation::AskFirst,
    listens: Some(false),
    open: None,
    status: false,
};

/// The composer of a panel 400 wide, which keeps what of it was pressed, and where its buttons say they are.
fn drawn(
    app: &mut TestAppContext,
    case: Case,
) -> (
    Entity<Stage<Press>>,
    Anchors,
    Entity<AddressBar>,
    &mut VisualTestContext,
) {
    let files = app.update(|cx| cx.new(|_| Tray::default()));
    drawn_with(app, 400., case, files)
}

/// The composer with these files over its field, in a panel `width` wide that takes files.
fn drawn_with(
    app: &mut TestAppContext,
    width: f32,
    case: Case,
    files: Entity<Tray>,
) -> (
    Entity<Stage<Press>>,
    Anchors,
    Entity<AddressBar>,
    &mut VisualTestContext,
) {
    let input =
        app.update(|cx| cx.new(|cx| AddressBar::with_placeholder(cx, case.typed, "").multiline(8)));
    let anchors = Anchors::default();
    let (marks, text) = (anchors.clone(), input.clone());
    let (stage, cx) = staged(app, width, move |window, cx| {
        let held = text.read(cx);
        let field = Field {
            input: text.clone().into_any_element(),
            focused: held.focus_handle(cx).is_focused(window),
            files: files.clone(),
            ready: is_ready(files.read(cx), held.text()),
            on: case.on,
            card: case.card,
            listens: case.listens,
        };
        let line = Line {
            part: case.part,
            held: case.on,
            open: case.open,
            anchors: &marks,
            warning: None,
            model: "gpt-6-luna".into(),
        };
        let status = case.status.then(|| div().h(px(20.)));
        let keep =
            |stage: &mut Stage<Press>, press, _: &mut Window, _: &mut Context<Stage<Press>>| {
                stage.pressed.push(press);
            };
        let composer = composed(field, status, line, LIGHT, cx, keep);
        takes_files(div().w_full().child(composer), &files, &text).into_any_element()
    });
    (stage, anchors, input, cx)
}

#[test]
fn the_composer_has_the_measures_of_the_canvas() {
    let mut app = TestAppContext::single();
    let (.., cx) = drawn(&mut app, IDLE_CASE);
    // 8 over the field, 12 beside and under it; the line's words 6 under the field and 10 from its side.
    assert_eq!(measured(cx, "composer"), [0., 0., 400., 94.]);
    assert_eq!(measured(cx, "field"), [12., 8., 376., 52.]);
    assert_eq!(measured(cx, "words"), [12., 8., 278., 52.]);
    assert_eq!(measured(cx, "voice"), [298., 15., 38., 38.]);
    assert_eq!(measured(cx, "send"), [344., 15., 38., 38.]);
    let [left, top, width, height] = measured(cx, "line words");
    assert_eq!([left, top, height], [22., 66., 16.]);
    // The longest of the lines is 239 wide in the font.
    assert!(width >= 241., "{width}");
    assert_eq!(measured(cx, "line attach"), [308., 62., 24., 24.]);
    assert_eq!(measured(cx, "line sees"), [334., 62., 24., 24.]);
    assert_eq!(measured(cx, "line model"), [360., 62., 24., 24.]);
}

#[test]
fn the_field_grows_to_eight_lines_with_its_button_at_the_foot() {
    for (lines, height) in [(1, 52.), (2, 74.), (3, 96.), (8, 206.), (12, 206.)] {
        let mut app = TestAppContext::single();
        let (_, _, input, cx) = drawn(&mut app, IDLE_CASE);
        input.update(cx, |input, cx| {
            input.set_text(vec!["one"; lines].join("\n"), cx);
        });
        cx.run_until_parked();
        assert_eq!(measured(cx, "field"), [12., 8., 376., height], "{lines}");
        assert_eq!(
            measured(cx, "send"),
            [344., 8. + height - 45., 38., 38.],
            "{lines}"
        );
    }
}

#[test]
fn what_the_microphone_does_stands_over_the_field_which_stays_at_the_foot() {
    let mut app = TestAppContext::single();
    let status = Case {
        status: true,
        ..IDLE_CASE
    };
    let (.., cx) = drawn(&mut app, status);
    // A line of 20 and the gap over the field: the composer, at the foot of its panel, grows upwards, and the button that
    // was pressed stays as far from the foot as it was.
    assert_eq!(measured(cx, "composer")[3], 116.);
    assert_eq!(measured(cx, "voice"), [298., 37., 38., 38.]);
}

#[test]
fn stop_stands_in_the_place_of_send_while_there_is_nothing_to_send() {
    // What is typed, whether a run is on and has a card, and whether Stop and Send are there.
    for (typed, on, card, stop, send) in [
        ("", false, false, false, true),
        ("Go on", false, false, false, true),
        ("", true, true, true, false),
        ("Go on", true, true, false, true),
        ("", true, false, true, false),
        ("Go on", true, false, true, true),
    ] {
        let mut app = TestAppContext::single();
        let case = Case {
            typed,
            on,
            card,
            ..IDLE_CASE
        };
        let (_, _, _, cx) = drawn(&mut app, case);
        let state = format!("{typed:?} on {on} card {card}");
        let there = [cx.debug_bounds("stop"), cx.debug_bounds("send")];
        assert_eq!(there.map(|at| at.is_some()), [stop, send], "{state}");
        // The last of them is at the field's end, whichever it is.
        let last = if send { "send" } else { "stop" };
        assert_eq!(measured(cx, last), [344., 15., 38., 38.], "{state}");
        // The microphone is left of it.
        assert_eq!(measured(cx, "voice"), [298., 15., 38., 38.], "{state}");
        if stop && send {
            assert_eq!(measured(cx, "stop"), [252., 15., 38., 38.], "{state}");
        }
    }
}

#[test]
fn each_part_of_the_composer_is_pressed_for_itself() {
    let mut app = TestAppContext::single();
    let typed = Case {
        typed: "Go on",
        ..IDLE_CASE
    };
    let (stage, _, _, cx) = drawn(&mut app, typed);
    for name in [
        "send",
        "line part",
        "line attach",
        "line sees",
        "line model",
        "voice",
    ] {
        press(cx, name);
    }
    // Beside the words, where the field's own edge is.
    let words = place(cx, "words");
    cx.simulate_click(
        words.origin + gpui::point(px(5.), px(5.)),
        Modifiers::none(),
    );
    stage.read_with(cx, |stage, _| {
        assert_eq!(
            stage.pressed,
            [
                Press::Send,
                Press::Menu(Popup::SidAutonomy),
                Press::Attach,
                Press::Menu(Popup::SidOptions),
                Press::Menu(Popup::SidModel),
                Press::Voice,
                Press::Field,
            ]
        );
    });
}

#[test]
fn nothing_is_sent_from_an_empty_field() {
    let mut app = TestAppContext::single();
    let (stage, _, _, cx) = drawn(&mut app, IDLE_CASE);
    press(cx, "send");
    stage.read_with(cx, |stage, _| assert_eq!(stage.pressed, []));
}

#[test]
fn a_run_holds_the_model_and_the_way_of_taking_part() {
    let mut app = TestAppContext::single();
    let on = Case {
        on: true,
        card: true,
        ..IDLE_CASE
    };
    let (stage, _, _, cx) = drawn(&mut app, on);
    for name in [
        "line part",
        "line model",
        "line sees",
        "line attach",
        "voice",
        "stop",
    ] {
        press(cx, name);
    }
    // How the page is seen can be looked at, with its choices held in the menu itself, and files go to the run that is on.
    let pressed = [
        Press::Menu(Popup::SidOptions),
        Press::Attach,
        Press::Voice,
        Press::Stop,
    ];
    stage.read_with(cx, |stage, _| assert_eq!(stage.pressed, pressed));
}

#[test]
fn the_second_press_of_a_double_one_on_send_does_not_stop_the_run() {
    let mut app = TestAppContext::single();
    let on = Case {
        on: true,
        ..IDLE_CASE
    };
    let (stage, _, _, cx) = drawn(&mut app, on);
    let position = place(cx, "stop").center();
    let press = |cx: &mut VisualTestContext, click_count| {
        let modifiers = Modifiers::none();
        let button = MouseButton::Left;
        cx.simulate_event(MouseDownEvent {
            position,
            modifiers,
            button,
            click_count,
            first_mouse: false,
        });
        cx.simulate_event(MouseUpEvent {
            position,
            modifiers,
            button,
            click_count,
        });
    };
    let stops = |cx: &mut VisualTestContext| stage.read_with(cx, |stage, _| stage.pressed.len());
    press(cx, 2);
    assert_eq!(stops(cx), 0);
    // Whoever goes on pressing means it.
    press(cx, 3);
    assert_eq!(stops(cx), 1);
    press(cx, 1);
    assert_eq!(stops(cx), 2);
}

#[test]
fn a_menu_hangs_over_its_own_button() {
    let mut app = TestAppContext::single();
    let (_, anchors, _, cx) = drawn(&mut app, IDLE_CASE);
    for (menu, button) in [
        (Popup::SidAutonomy, "line part"),
        (Popup::SidOptions, "line sees"),
        (Popup::SidModel, "line model"),
    ] {
        assert_eq!(anchors.get(menu), Some(place(cx, button)), "{button}");
    }
}

#[test]
fn the_line_says_what_the_chosen_way_of_taking_part_does() {
    let ways = [
        (Participation::AskFirst, "Asks before", "Ask first: "),
        (Participation::Auto, "Decides by itself", "Auto: "),
        (Participation::ReadOnly, "Reads and searches", "Read only: "),
        (Participation::Steps, "Checks with you", "Step by step: "),
    ];
    for (part, words, help) in ways {
        let (said, helped) = row::says(part);
        assert!(said.starts_with(words) && helped.starts_with(help));
        let (_, untold) = drawn_in(true, || {
            let mut app = TestAppContext::single();
            drawn(&mut app, Case { part, ..IDLE_CASE });
        });
        assert!(untold.is_empty(), "no Korean for {untold:?}");
    }
}

#[test]
fn the_empty_field_asks_for_what_words_would_do() {
    let asks = |sidebar: &Sidebar, on| asks_for(on, sidebar.missions.snapshot(&sidebar.mission));
    in_a_panel(|sidebar, cx| {
        assert_eq!(asks(sidebar, false), IDLE);
        begin(sidebar, cx);
        assert_eq!(asks(sidebar, true), BUSY);
        let question = |id: &str| Question {
            id: id.into(),
            text: "Which of the two?".into(),
            ..Question::default()
        };
        let answered = |id: &str| Change::Answered {
            ask: AskId {
                leg: 1,
                id: id.into(),
            },
            said: "The second".into(),
            card: "The second".into(),
        };
        // A detail has a field of its own, and leave is given with a button: words are told to the run.
        let detail = Question {
            about: "Mobile phone number".into(),
            ..question("d1")
        };
        show(sidebar, Change::Asked { question: detail }, cx);
        assert_eq!(asks(sidebar, true), BUSY);
        let leave = Question {
            tool: true,
            ..question("l1")
        };
        show(sidebar, Change::Asked { question: leave }, cx);
        assert_eq!(asks(sidebar, true), BUSY);
        // The first one open is the one that words go to.
        let reply = question("q1");
        show(sidebar, Change::Asked { question: reply }, cx);
        assert_eq!(asks(sidebar, true), BUSY);
        show(sidebar, answered("l1"), cx);
        assert_eq!(asks(sidebar, true), ASKED);
        // Nor is a question of a run before this one what words answer, as the harness has it.
        let mut later = sidebar.missions.snapshot(&sidebar.mission).cloned();
        later.as_mut().expect("the mission is held").leg += 1;
        assert_eq!(asks_for(true, later.as_ref()), BUSY);
        show(sidebar, answered("q1"), cx);
        assert_eq!(asks(sidebar, true), BUSY);
        // With no run on, words begin one, whatever is still open.
        assert_eq!(asks(sidebar, false), IDLE);
    });
    let (_, untold) = drawn_in(true, || [IDLE, BUSY, ASKED].map(t));
    assert!(untold.is_empty(), "no Korean for {untold:?}");
}
