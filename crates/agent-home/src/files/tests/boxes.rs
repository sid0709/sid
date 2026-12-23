//! The box's files: how they come in, what they show, and how they go.

use std::{fs, rc::Rc, sync::Arc};

use gpui::{ClipboardItem, Image, ImageFormat, Task};
use image::{Rgb, RgbImage};
use sid_harness::work::{Handed, Unfit};

use super::*;

/// A folder of the person's with three files and a folder in it.
struct Mine(tempfile::TempDir);

impl Mine {
    fn new() -> Self {
        let folder = tempfile::tempdir().unwrap();
        fs::write(folder.path().join("lamps.txt"), "Three lamps").unwrap();
        fs::write(folder.path().join("prices.csv"), "lamp,price\nBrass,42").unwrap();
        RgbImage::from_pixel(9, 9, Rgb([200, 10, 20]))
            .save(folder.path().join("lamp.png"))
            .unwrap();
        fs::create_dir(folder.path().join("Photos")).unwrap();
        Self(folder)
    }

    fn at(&self, name: &str) -> PathBuf {
        self.0.path().join(name)
    }

    fn all(&self, names: &[&str]) -> Vec<PathBuf> {
        names.iter().map(|name| self.at(name)).collect()
    }
}

impl Shown<'_> {
    fn with_tray<R>(&mut self, change: impl FnOnce(&mut Tray, &mut Context<Tray>) -> R) -> R {
        let tray = self.view.read_with(self.cx, |view, _| view.tray.clone());
        let result = tray.update(self.cx, change);
        self.cx.run_until_parked();
        result
    }

    /// The keys and the names of the cards in the box, in their order, and why others are not in it.
    fn held(&mut self) -> (Vec<(u64, String)>, Vec<(String, Unfit)>) {
        self.with_tray(|tray, _| tray.listed())
    }

    fn names(&mut self) -> Vec<String> {
        self.held().0.into_iter().map(|(_, name)| name).collect()
    }
}

#[gpui::test]
fn files_come_in_as_cards_and_a_press_takes_one_back(app: &mut TestAppContext) {
    let mine = Mine::new();
    let mut shown = Shown::new(app, 356., Vec::new());
    assert!(!crate::named::has("files"), "an empty box shows nothing");
    shown.with_tray(|tray, cx| {
        tray.take_files(mine.all(&["lamps.txt", "lamp.png", "prices.csv"]), cx);
        assert!(tray.is_busy() && !tray.has_files(), "they are being looked at");
    });
    assert_eq!(shown.names(), ["lamps.txt", "lamp.png", "prices.csv"]);
    assert!(shown.with_tray(|tray, _| tray.has_files() && !tray.is_busy()));
    // Two beside each other, then the third under them.
    let keys: Vec<u64> = shown.held().0.iter().map(|(key, _)| *key).collect();
    let places: Vec<_> = keys
        .iter()
        .map(|key| shown.measured(&format!("file-{key}")))
        .collect();
    assert_eq!(
        places,
        [
            [0., 0., 168., 44.],
            [174., 0., 168., 44.],
            [0., 50., 168., 44.]
        ]
    );
    // The same file again is the one that is there.
    shown.with_tray(|tray, cx| tray.take_files(mine.all(&["lamp.png"]), cx));
    assert_eq!(shown.names().len(), 3);

    shown.press(&format!("file-{}-back", keys[1]));
    assert_eq!(shown.names(), ["lamps.txt", "prices.csv"]);
    let presses = shown.view.read_with(shown.cx, |view, _| view.box_presses.get());
    assert_eq!(presses, 0, "the press was the button's alone");
}

#[gpui::test]
fn what_cannot_be_handed_over_is_said_until_something_else_is_done(app: &mut TestAppContext) {
    let mine = Mine::new();
    let mut shown = Shown::new(app, 224., Vec::new());
    shown.with_tray(|tray, cx| {
        tray.take_files(mine.all(&["Photos", "lamps.txt", "gone.txt"]), cx);
    });
    let (held, unfit) = shown.held();
    assert_eq!(held.len(), 1);
    assert_eq!(
        unfit,
        [
            ("Photos".into(), Unfit::Folder),
            ("gone.txt".into(), Unfit::Gone)
        ]
    );
    assert!(shown.measured("files")[3] > 44. + 2. * 16., "and is seen");
    shown.with_tray(|tray, cx| tray.take_files(mine.all(&["prices.csv"]), cx));
    assert_eq!(shown.held().1, []);

    // Alone in the box it is said too.
    let mut app = app.new_app();
    let mut shown = Shown::new(&mut app, 224., Vec::new());
    shown.with_tray(|tray, cx| tray.take_files(mine.all(&["Photos"]), cx));
    assert!(crate::named::has("files"));
    assert!(!shown.with_tray(|tray, _| tray.has_files()));
}

#[gpui::test]
fn many_files_scroll_in_the_box_and_do_not_grow_it(app: &mut TestAppContext) {
    let folder = tempfile::tempdir().unwrap();
    let paths: Vec<PathBuf> = (0..40)
        .map(|at| {
            let path = folder.path().join(format!("{at}.txt"));
            fs::write(&path, "x").unwrap();
            path
        })
        .collect();
    let mut shown = Shown::new(app, 224., Vec::new());
    shown.with_tray(|tray, cx| tray.take_files(paths, cx));
    assert_eq!(shown.names().len(), 40);
    assert_eq!(shown.measured("files"), [0., 0., 224., 172.]);
}

#[gpui::test]
fn the_person_chooses_files_in_the_systems_window(app: &mut TestAppContext) {
    let mine = Mine::new();
    let mut shown = Shown::new(app, 356., Vec::new());
    let chosen = Rc::new(std::cell::RefCell::new(Some(mine.all(&["lamps.txt", "prices.csv"]))));
    let given = chosen.clone();
    shown.with_tray(|tray, cx| {
        tray.chosen_by(move |_| Task::ready(given.borrow_mut().take()));
        tray.choose(cx);
    });
    assert_eq!(shown.names(), ["lamps.txt", "prices.csv"]);
    // They close it with nothing chosen.
    shown.with_tray(|tray, cx| tray.choose(cx));
    assert_eq!(shown.names().len(), 2);
}

#[gpui::test]
fn a_paste_takes_files_and_pictures_and_leaves_words_to_the_field(app: &mut TestAppContext) {
    let mut shown = Shown::new(app, 356., Vec::new());
    let paste = |shown: &mut Shown<'_>| {
        shown.with_tray(|tray, cx| tray.paste("Pasted picture".into(), cx))
    };
    assert!(!paste(&mut shown), "nothing is on the clipboard");
    shown
        .cx
        .write_to_clipboard(ClipboardItem::new_string("Three lamps".into()));
    assert!(!paste(&mut shown), "words are the field's");

    let mut png = std::io::Cursor::new(Vec::new());
    RgbImage::from_pixel(9, 9, Rgb([200, 10, 20]))
        .write_to(&mut png, image::ImageFormat::Png)
        .unwrap();
    let picture = Image::from_bytes(ImageFormat::Png, png.into_inner());
    shown
        .cx
        .write_to_clipboard(ClipboardItem::new_image(&picture));
    assert!(paste(&mut shown));
    assert_eq!(shown.names(), ["Pasted picture.png"]);
    // The same picture again is the one that is there.
    assert!(paste(&mut shown));
    assert_eq!(shown.names().len(), 1);

    // Files copied in the file manager come with their names as words: the files are what is meant.
    shown
        .cx
        .write_to_clipboard(ClipboardItem::new_string("lamps.txt".into()));
    let mine = Mine::new();
    let _ = COPIED.set(mine.all(&["lamps.txt"]));
    shown.with_tray(|tray, _| tray.copied_by(|| COPIED.get().cloned().unwrap_or_default()));
    assert!(paste(&mut shown));
    assert_eq!(shown.names(), ["Pasted picture.png", "lamps.txt"]);
}

static COPIED: std::sync::OnceLock<Vec<PathBuf>> = std::sync::OnceLock::new();

#[gpui::test]
fn files_on_their_way_stay_in_sight_until_it_is_said_how_it_went(app: &mut TestAppContext) {
    let mine = Mine::new();
    let mut shown = Shown::new(app, 356., Vec::new());
    shown.with_tray(|tray, cx| tray.take_files(mine.all(&["lamps.txt", "prices.csv"]), cx));
    let key = shown.held().0[0].0;
    let going = shown.with_tray(|tray, cx| tray.go(cx));
    assert_eq!(
        going,
        [
            Handed::File(mine.at("lamps.txt")),
            Handed::File(mine.at("prices.csv"))
        ]
    );
    assert!(shown.with_tray(|tray, _| tray.is_busy() && !tray.has_files()));
    assert!(crate::named::has(&format!("file-{key}")));
    assert!(
        !crate::named::has(&format!("file-{key}-back")),
        "one on its way is not taken back"
    );
    // The second could not be copied: both are here again, and it is said which.
    shown.with_tray(|tray, cx| tray.came_back(Some((1, Unfit::Unkept)), cx));
    assert_eq!(shown.held().1, [("prices.csv".into(), Unfit::Unkept)]);
    assert!(crate::named::has(&format!("file-{key}-back")));
    assert!(shown.with_tray(|tray, _| tray.has_files() && !tray.is_busy()));

    // One that comes in while they are on their way is not of them, and waits for the next message.
    shown.with_tray(|tray, cx| {
        tray.go(cx);
        tray.take(
            vec![Handed::Bytes {
                name: "note.txt".into(),
                bytes: Arc::from(&b"Brass"[..]),
            }],
            cx,
        );
    });
    shown.with_tray(|tray, cx| tray.went(cx));
    assert_eq!(shown.names(), ["note.txt"]);
}
