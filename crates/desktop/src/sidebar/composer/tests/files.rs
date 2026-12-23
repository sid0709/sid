//! Files in the panel's box: they stand over its words, and come in by the clip, dropped on the panel or pasted.

use std::{cell::Cell, fs, path::PathBuf};

use gpui::{ClipboardItem, FileDropEvent, Image, ImageFormat, Task};
use sid_harness::work::Handed;

use super::*;

/// The panel's files, some of the person's among them.
struct Files {
    tray: Entity<Tray>,
    home: tempfile::TempDir,
}

impl Files {
    fn new(app: &mut TestAppContext) -> Self {
        Self {
            tray: app.update(|cx| cx.new(|_| Tray::default())),
            home: tempfile::tempdir().unwrap(),
        }
    }

    fn mine(&self, names: &[&str]) -> Vec<PathBuf> {
        let mine = names.iter().map(|name| {
            let path = self.home.path().join(name);
            fs::write(&path, "words").unwrap();
            path
        });
        mine.collect()
    }

    fn take(&self, names: &[&str], cx: &mut VisualTestContext) {
        let paths = self.mine(names);
        self.tray.update(cx, |tray, cx| tray.take_files(paths, cx));
        cx.run_until_parked();
    }

    /// The names of what would go with the next words.
    fn names(&self, cx: &mut VisualTestContext) -> Vec<String> {
        cx.run_until_parked();
        self.tray.update(cx, |tray, cx| {
            let names = tray.go(cx).iter().map(Handed::name).collect();
            tray.came_back(None, cx);
            names
        })
    }
}

#[test]
fn files_stand_over_the_words_and_the_buttons_stay_at_the_foot() {
    // At the panel's first width two stand beside each other, and at its least they stand under each other.
    for (width, cards) in [(400., 44.), (296., 94.)] {
        let mut app = TestAppContext::single();
        let files = Files::new(&mut app);
        let (_, _, _, cx) = drawn_with(&mut app, width, IDLE_CASE, files.tray.clone());
        assert_eq!(measured(cx, "field"), [12., 8., width - 24., 52.]);
        files.take(
            &[
                "lamps.txt",
                "a very long name of a file that is cut in its middle.pdf",
            ],
            cx,
        );
        assert_eq!(
            measured(cx, "files"),
            [22., 18., width - 44., cards],
            "{width}"
        );
        let field = 62. + cards;
        assert_eq!(
            measured(cx, "field"),
            [12., 8., width - 24., field],
            "{width}"
        );
        assert_eq!(measured(cx, "words")[1], 18. + cards, "{width}");
        let send = [width - 56., 8. + field - 45., 38., 38.];
        assert_eq!(measured(cx, "send"), send, "{width}");
        // The line stays in the panel, however little room its words have.
        assert_eq!(measured(cx, "composer")[3], 42. + field, "{width}");
        let [left, _, wide, _] = measured(cx, "line voice");
        assert_eq!(left + wide, width - 16., "{width}");
        assert!(measured(cx, "line words")[2] > 60., "{width}");
    }
}

#[test]
fn many_files_do_not_take_the_chats_room() {
    let mut app = TestAppContext::single();
    let files = Files::new(&mut app);
    let (_, _, _, cx) = drawn_with(&mut app, 296., IDLE_CASE, files.tray.clone());
    let names: Vec<String> = (0..30).map(|at| format!("{at}.txt")).collect();
    let names: Vec<&str> = names.iter().map(String::as_str).collect();
    files.take(&names, cx);
    assert_eq!(files.names(cx).len(), 30);
    assert_eq!(measured(cx, "files")[3], 172.);
}

#[test]
fn files_alone_can_be_sent_and_words_wait_for_files_on_their_way() {
    let mut app = TestAppContext::single();
    let files = Files::new(&mut app);
    let (stage, _, input, cx) = drawn_with(&mut app, 400., IDLE_CASE, files.tray.clone());
    let sends = |cx: &mut VisualTestContext| {
        press(cx, "send");
        stage.update(cx, |stage, _| {
            std::mem::take(&mut stage.pressed) == [Press::Send]
        })
    };
    let ready = |words: &str, cx: &mut VisualTestContext| {
        files.tray.read_with(cx, |tray, _| is_ready(tray, words))
    };
    assert!(!sends(cx) && !ready("", cx) && !ready(" \n", cx) && ready("Go on", cx));
    // While a file is being looked at.
    let paths = files.mine(&["lamps.txt"]);
    files.tray.update(cx, |tray, cx| tray.take_files(paths, cx));
    assert!(!ready("", cx) && !ready("Go on", cx));
    cx.run_until_parked();
    assert!(sends(cx) && ready("", cx) && ready("Go on", cx));
    // While it is on its way.
    files.tray.update(cx, |tray, cx| tray.go(cx));
    input.update(cx, |input, cx| input.set_text("Go on", cx));
    cx.run_until_parked();
    assert!(!sends(cx) && !ready("Go on", cx));
    files.tray.update(cx, |tray, cx| tray.went(cx));
    cx.run_until_parked();
    assert!(sends(cx) && !ready("", cx));
}

#[test]
fn files_dropped_on_the_panel_are_its_own_and_not_the_windows() {
    let mut app = TestAppContext::single();
    let files = Files::new(&mut app);
    let (_, _, input, cx) = drawn_with(&mut app, 400., IDLE_CASE, files.tray.clone());
    let window = Rc::new(Cell::new(0));
    let (panel, reached) = (window.clone(), window.clone());
    // The panel in a window that takes what is dropped beside it, as the browser's does.
    let (tray, field) = (files.tray.clone(), input.clone());
    let (_, cx) = staged::<Press>(cx, 400., move |_, _| {
        let reached = reached.clone();
        div()
            .w_full()
            .on_drop(move |_: &ExternalPaths, _, _| reached.set(reached.get() + 1))
            .child(div().h(px(50.)).debug_selector(|| "page".into()))
            .child(takes_files(
                div()
                    .h(px(50.))
                    .debug_selector(|| "panel".into())
                    .child(field.clone()),
                &tray,
                &field,
            ))
            .into_any_element()
    });
    let mut dropped = |name| {
        let position = place(cx, name).center();
        // GPUI lets nobody else make a drop with paths in it: this shows whose it is.
        let paths = ExternalPaths::default();
        cx.simulate_event(FileDropEvent::Entered { position, paths });
        cx.simulate_event(FileDropEvent::Submit { position });
        cx.run_until_parked();
        let focused = cx.update(|window, cx| input.read(cx).focus_handle(cx).is_focused(window));
        (panel.get(), focused)
    };
    assert_eq!(dropped("page"), (1, false));
    // The person goes on to write.
    assert_eq!(dropped("panel"), (1, true));
}

#[test]
fn the_clip_takes_the_files_the_person_chooses() {
    let mut app = TestAppContext::single();
    let files = Files::new(&mut app);
    let chosen = files.mine(&["lamps.txt", "prices.csv"]);
    let (_, _, _, cx) = drawn_with(&mut app, 400., IDLE_CASE, files.tray.clone());
    files.tray.update(cx, |tray, cx| {
        tray.chosen_by(move |_| Task::ready(Some(chosen.clone())));
        tray.choose(cx);
    });
    assert_eq!(files.names(cx), ["lamps.txt", "prices.csv"]);
}

thread_local! {
    /// The files on the clipboard of a test, as the system's file manager puts them there.
    static COPIED: std::cell::RefCell<Vec<PathBuf>> = const { std::cell::RefCell::new(Vec::new()) };
}

#[test]
fn what_is_pasted_goes_with_the_words_or_among_them() {
    let mut app = TestAppContext::single();
    let files = Files::new(&mut app);
    let (_, _, input, cx) = drawn_with(&mut app, 400., IDLE_CASE, files.tray.clone());
    let copied = || COPIED.with(|copied| copied.borrow().clone());
    files.tray.update(cx, |tray, _| tray.copied_by(copied));
    let paste = |cx: &mut VisualTestContext, what: ClipboardItem| {
        cx.update(|window, cx| window.focus(&input.read(cx).focus_handle(cx)));
        cx.write_to_clipboard(what);
        cx.dispatch_action(Paste);
        cx.run_until_parked();
        input.read_with(cx, |input, _| input.text().to_owned())
    };
    assert_eq!(
        paste(cx, ClipboardItem::new_string("Compare ".into())),
        "Compare "
    );
    assert_eq!(files.names(cx), Vec::<String>::new());

    let picture = Image::from_bytes(ImageFormat::Png, b"\x89PNG\r\n\x1a\n....".to_vec());
    assert_eq!(paste(cx, ClipboardItem::new_image(&picture)), "Compare ");
    assert_eq!(files.names(cx), ["Pasted picture.png"]);

    // A file copied in the file manager has its name on the clipboard as words.
    COPIED.with(|copied| copied.replace(files.mine(&["lamps.txt"])));
    assert_eq!(
        paste(cx, ClipboardItem::new_string("lamps.txt".into())),
        "Compare "
    );
    assert_eq!(files.names(cx), ["Pasted picture.png", "lamps.txt"]);

    COPIED.with(|copied| copied.replace(Vec::new()));
    assert_eq!(
        paste(cx, ClipboardItem::new_string("these".into())),
        "Compare these"
    );
    assert_eq!(files.names(cx).len(), 2);
}
