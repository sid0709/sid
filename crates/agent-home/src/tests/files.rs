//! Files in Full Agent: those that go with the person's words, and those of a mission's chat.

use std::{fs, path::PathBuf};

use gpui::{Bounds, ClipboardItem, Image, ImageFormat, Pixels, Task, TestAppContext, px, size};
use sid_harness::{
    mission::{AskAnswer, AskId, Change, Intent, MadeFile},
    run::Question,
    work::{Handed, Unfit},
};

use super::Stage;
use crate::{
    LiveRequest,
    files::{Press, Told},
};

/// A file of the person's, in a folder that goes with what is returned.
fn mine() -> (tempfile::TempDir, PathBuf) {
    let folder = tempfile::tempdir().unwrap();
    let path = folder.path().join("lamps.txt");
    fs::write(&path, "Three lamps").unwrap();
    (folder, path)
}

/// A file of a chat, as its mission keeps it.
fn kept(name: &str) -> MadeFile {
    MadeFile {
        name: name.into(),
        path: PathBuf::from("/chat").join(name),
        called: "PDF".into(),
        media: "application/pdf".into(),
        bytes: 84_231,
        note: String::new(),
    }
}

impl Stage<'_> {
    /// The person chooses these in the system's window, which the button under the field opens.
    fn choose(&mut self, paths: &[PathBuf]) {
        let paths = paths.to_vec();
        self.home.update(self.cx, |home, cx| {
            home.composer_files().update(cx, |files, _| {
                files.chosen_by(move |_| Task::ready(Some(paths.clone())));
            });
        });
        self.click("fa-add-files");
    }

    fn holds_files(&mut self) -> bool {
        self.home
            .read_with(self.cx, |home, cx| home.composer_files().read(cx).has_files())
    }

    fn written(&mut self) -> String {
        self.home
            .read_with(self.cx, |home, cx| home.prompt.read(cx).text().to_owned())
    }

    fn high(&mut self, name: &str) -> f32 {
        let at: Bounds<Pixels> = self.at(name).unwrap_or_else(|| panic!("{name} is drawn"));
        f32::from(at.size.height)
    }
}

#[test]
fn files_stand_over_the_words_and_go_with_them() {
    let mut app = TestAppContext::single();
    let mut stage = Stage::open(&mut app);
    let (_folder, path) = mine();
    stage.write("Which is the brightest?");
    assert_eq!(stage.high("fa-composer"), 52.);
    stage.choose(std::slice::from_ref(&path));
    assert!(stage.shows("files") && stage.holds_files());
    // 10 over the card of 44, the words under it.
    assert_eq!(stage.high("fa-composer"), 106.);
    stage.send("Which is the brightest?");
    let files = vec![Handed::File(path.clone())];
    let start = LiveRequest::Start {
        goal: "Which is the brightest?".into(),
        files: files.clone(),
    };
    assert_eq!(stage.asked(), [start]);
    // They stay in sight, and nothing else is sent, until the window says that they went.
    assert!(stage.shows("files") && !stage.holds_files());
    stage.send("And the cheapest?");
    assert_eq!(stage.asked(), []);
    assert_eq!(stage.written(), "And the cheapest?");
    stage.home.update(stage.cx, |home, cx| home.files_went(cx));
    stage.cx.run_until_parked();
    assert!(!stage.shows("files"));
    assert_eq!(stage.high("fa-composer"), 52.);
    stage.click("fa-send");
    let next = LiveRequest::Start {
        goal: "And the cheapest?".into(),
        files: Vec::new(),
    };
    assert_eq!(stage.asked(), [next]);

    // To a mission that is shown they go as its words do, or alone.
    let key = stage.begin("Which is the brightest?");
    stage.choose(std::slice::from_ref(&path));
    stage.send("");
    let alone = LiveRequest::Tell {
        mission: key,
        intent: Intent::Type {
            text: String::new(),
        },
        files,
    };
    assert_eq!(stage.asked(), [alone]);
    // It could not take them: they wait here again, and it is said which it was.
    stage.home.update(stage.cx, |home, cx| {
        home.files_came_back(Some((0, Unfit::Gone)), cx);
    });
    stage.cx.run_until_parked();
    assert!(stage.holds_files());
    assert!(stage.high("files") > 44., "and why");
}

#[test]
fn files_go_with_the_answer_to_a_question_too() {
    let mut app = TestAppContext::single();
    let mut stage = Stage::open(&mut app);
    let key = stage.begin("Print the lamps");
    let question = Question {
        id: "q1".into(),
        text: "Which list?".into(),
        ..Question::default()
    };
    stage.run_says(key, Change::Asked { question });
    let ask = AskId {
        leg: 1,
        id: "q1".into(),
    };
    let of = ask.clone();
    stage
        .home
        .clone()
        .update_in(stage.cx, |home, window, cx| {
            home.answer_in_own_words(key, of, window, cx);
        });
    let (_folder, path) = mine();
    stage.choose(std::slice::from_ref(&path));
    stage.send("This one");
    let answer = AskAnswer::Text {
        text: "This one".into(),
    };
    let told = LiveRequest::Tell {
        mission: key,
        intent: Intent::Answer { ask, answer },
        files: vec![Handed::File(path)],
    };
    assert_eq!(stage.asked(), [told]);
}

#[test]
fn a_picture_pasted_into_the_field_stands_over_it_and_words_are_written_in_it() {
    let mut app = TestAppContext::single();
    let mut stage = Stage::open(&mut app);
    stage
        .home
        .clone()
        .update_in(stage.cx, |home, window, cx| home.focus_prompt(window, cx));
    stage
        .cx
        .write_to_clipboard(ClipboardItem::new_string("Three lamps".into()));
    let paste = |stage: &mut Stage<'_>| {
        let key = if cfg!(target_os = "macos") {
            "cmd-v"
        } else {
            "ctrl-v"
        };
        stage.cx.simulate_keystrokes(key);
        stage.cx.run_until_parked();
    };
    paste(&mut stage);
    assert_eq!(stage.written(), "Three lamps");
    assert!(!stage.shows("files"));

    let mut png = std::io::Cursor::new(Vec::new());
    image::RgbImage::from_pixel(9, 9, image::Rgb([200, 10, 20]))
        .write_to(&mut png, image::ImageFormat::Png)
        .unwrap();
    let picture = Image::from_bytes(ImageFormat::Png, png.into_inner());
    stage
        .cx
        .write_to_clipboard(ClipboardItem::new_image(&picture));
    paste(&mut stage);
    assert_eq!(stage.written(), "Three lamps", "nothing more is written");
    assert!(stage.holds_files());
}

#[test]
fn the_files_of_a_chat_are_cards_in_it() {
    let mut app = TestAppContext::single();
    let mut stage = Stage::open(&mut app);
    stage.cx.simulate_resize(size(px(1440.), px(900.)));
    let key = stage.begin("Print the lamps");
    let lamps = kept("lamps.pdf");
    let given = Change::Given {
        files: vec![lamps.clone(), kept("prices.pdf")],
        alone: true,
    };
    stage.run_says(key, given);
    let said = "lamps.pdf, prices.pdf".to_owned();
    stage.run_says(key, Change::Said { text: said });
    let pdf = kept("list.pdf");
    stage.run_says(key, Change::File { file: pdf.clone() });

    // The lines are the person's first words, the files, the words that only name them, and the file that was made.
    let pressed = |file: &MadeFile, press| LiveRequest::File {
        mission: key,
        file: file.clone(),
        press,
    };
    stage.click("fa-given-1-1-0");
    assert_eq!(stage.asked(), [pressed(&lamps, Press::Open)]);
    for (name, press) in [
        ("fa-file-1-3-words", Press::Open),
        ("fa-file-1-3-Reveal", Press::Reveal),
        ("fa-file-1-3-Save", Press::Save),
    ] {
        stage.click(name);
        assert_eq!(stage.asked(), [pressed(&pdf, press)]);
    }
    // The person's stand at the right, Sid's under his words.
    let at = |stage: &mut Stage<'_>, name: &str| {
        let at = stage.at(name).unwrap_or_else(|| panic!("{name} is drawn"));
        (f32::from(at.left()), f32::from(at.right()))
    };
    let (panel, card) = (at(&mut stage, "fa-panel"), at(&mut stage, "fa-file-1-3"));
    let person = at(&mut stage, "fa-given-1-1-1");
    assert_eq!(person.1, card.1, "both end where the conversation ends");
    assert!(card.0 - panel.0 >= 32. && person.0 > card.0);
}

#[test]
fn a_card_says_what_came_of_a_press_for_a_moment() {
    let mut app = TestAppContext::single();
    let mut stage = Stage::open(&mut app);
    let key = stage.begin("Print the lamps");
    let (pdf, other) = (kept("list.pdf"), kept("other.pdf"));
    stage.run_says(key, Change::File { file: pdf.clone() });
    stage.run_says(key, Change::File { file: other.clone() });
    stage.home.update(stage.cx, |home, cx| {
        home.tell_of_file(pdf.path.clone(), Told::Saved, cx);
    });
    stage.cx.run_until_parked();
    let told = |stage: &mut Stage<'_>, file: &MadeFile| {
        stage.home.read_with(stage.cx, |home, _| home.told_of(file))
    };
    assert_eq!(told(&mut stage, &pdf), Some(Told::Saved));
    assert_eq!(told(&mut stage, &other), None);
    // The view is drawn again when that is over, and not only at the next minute.
    let beat = stage.home.read_with(stage.cx, |home, _| home.next_beat_at(0));
    assert!(beat <= std::time::Duration::from_millis(1801), "{beat:?}");
}
