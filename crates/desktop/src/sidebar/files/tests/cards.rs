//! The cards of a chat's files, as the panel draws them: where they stand, what a press on them does, and what they say.

use std::{path::PathBuf, time::Duration};

use agent_home::files::{Press, Says, Told};
use gpui::{Context, Entity, TestAppContext, VisualTestContext, Window, prelude::*};
use sid_harness::{
    mission::MadeFile,
    work::{Handed, Unfit},
};

use super::*;
use crate::{
    locale::testing::drawn_in,
    sidebar::{
        files::{cards, says::says},
        view::stage::{Stage, measured, press, staged},
    },
};

/// How wide the chat is in a panel of its first width, and in the narrowest.
const WIDTHS: [f32; 2] = [372., 268.];

type Pressed = (String, Press);

fn file(name: &str, there: bool) -> MadeFile {
    MadeFile {
        name: name.into(),
        path: there
            .then(|| PathBuf::from("/chats/1").join(name))
            .unwrap_or_default(),
        called: "PDF".into(),
        media: "application/pdf".into(),
        bytes: 1200,
        note: String::new(),
    }
}

fn act(
    stage: &mut Stage<Pressed>,
    file: &MadeFile,
    press: Press,
    _: &mut Window,
    _: &mut Context<Stage<Pressed>>,
) {
    stage.pressed.push((file.name.clone(), press));
}

fn taken(stage: &Entity<Stage<Pressed>>, cx: &mut VisualTestContext) -> Vec<Pressed> {
    stage.update(cx, |stage, _| std::mem::take(&mut stage.pressed))
}

#[test]
fn the_files_of_a_message_stand_at_the_right_and_open() {
    for width in WIDTHS {
        let mut app = TestAppContext::single();
        let (stage, cx) = staged(&mut app, width, |_, cx| {
            let long = "a very long name of a file that is cut in its middle.pdf";
            let files = [
                file("CV.pdf", true),
                file(long, true),
                file("gone.pdf", false),
            ];
            cards::given(4, &files, false, cx, act).into_any_element()
        });
        // One under the other: two are wider than what a person says can be.
        let left = width - 168.;
        assert_eq!(
            measured(cx, "sid-given-4-0"),
            [left, 0., 168., 44.],
            "{width}"
        );
        assert_eq!(
            measured(cx, "sid-given-4-1"),
            [left, 50., 168., 44.],
            "{width}"
        );
        for name in ["sid-given-4-0", "sid-given-4-2"] {
            press(cx, name);
        }
        // One that is gone has nothing to open.
        assert_eq!(taken(&stage, cx), [("CV.pdf".to_owned(), Press::Open)]);
    }
}

#[test]
fn a_made_file_has_a_card_as_wide_as_the_chat_with_what_can_be_done_with_it() {
    for width in WIDTHS {
        let mut app = TestAppContext::single();
        let (stage, cx) = staged(&mut app, width, |_, cx| {
            cards::made(7, &file("report.pdf", true), None, false, cx, act).into_any_element()
        });
        assert_eq!(measured(cx, "sid-file-7"), [0., 0., width, 60.], "{width}");
        for name in ["sid-file-7", "sid-file-7-Reveal", "sid-file-7-Save"] {
            press(cx, name);
        }
        let pressed = [Press::Open, Press::Reveal, Press::Save];
        let pressed = pressed.map(|press| ("report.pdf".to_owned(), press));
        assert_eq!(taken(&stage, cx), pressed, "{width}");
        let [left, _, wide, _] = measured(cx, "sid-file-7-Save");
        assert!(left + wide <= width, "{width}");
    }
}

#[test]
fn a_card_says_what_came_of_a_press_for_a_moment() {
    in_a_panel(|sidebar, _| {
        let (one, two) = (file("one.pdf", true), file("two.pdf", true));
        assert_eq!(sidebar.told_of_file(&one), None);
        sidebar.tell_of_file(&one, Told::Saved);
        assert_eq!(sidebar.told_of_file(&one), Some(Told::Saved));
        assert_eq!(sidebar.told_of_file(&two), None);
        assert!(!sidebar.expire_told());
        let said = sidebar.said_of_file.as_mut().unwrap();
        said.at = said.at.checked_sub(Duration::from_secs(2)).unwrap();
        // The panel is drawn once more without it.
        assert_eq!(sidebar.told_of_file(&one), None);
        assert!(sidebar.expire_told());
        assert!(!sidebar.expire_told());
    });
}

/// The start of a file of each kind the harness knows, and a name for it.
const KINDS: &[(&[u8], &str)] = &[
    (b"%PDF-1.7", "a"),
    (b"words", "a"),
    (b"<!doctype html>", "a"),
    (b"", "a"),
    (b"\0\x01\x02\x03\x04\x05\x06\x07\x08\x09\x0a\x0b", "a"),
    (b"PK\x03\x04", "a"),
    (b"\x89PNG\r\n\x1a\n", "a"),
    (b"\xFF\xD8\xFF", "a"),
    (b"GIF89a", "a"),
    (b"BM\x01\x02\x03\x04\0\0\0\0\x05\x06", "a"),
    (b"II*\0", "a"),
    (b"{\\rtf", "a"),
    (b"ID3", "a"),
    (b"OggS", "a"),
    (b"fLaC", "a"),
    (b"\x1A\x45\xDF\xA3", "a"),
    (b"\x1F\x8B", "a"),
    (b"7z\xBC\xAF\x27\x1C", "a"),
    (b"Rar!\x1A\x07", "a"),
    (b"RIFF\0\0\0\0WAVE", "a"),
    (b"RIFF\0\0\0\0WEBP", "a"),
    (b"RIFF\0\0\0\0AVI ", "a"),
    (b"\0\0\0\0ftypheic", "a"),
    (b"\0\0\0\0ftypavif", "a"),
    (b"\0\0\0\0ftypM4A ", "a"),
    (b"\0\0\0\0ftypqt  ", "a"),
    (b"\0\0\0\0ftypisom", "a"),
    (b"\xD0\xCF\x11\xE0\xA1\xB1\x1A\xE1", "a.xls"),
    (b"\xD0\xCF\x11\xE0\xA1\xB1\x1A\xE1", "a.ppt"),
    (b"\xD0\xCF\x11\xE0\xA1\xB1\x1A\xE1", "a.doc"),
    (b"words", "a.csv"),
    (b"words", "a.tsv"),
    (b"words", "a.md"),
    (b"words", "a.json"),
    (b"words", "a.xml"),
    (b"words", "a.yaml"),
    (b"words", "a.py"),
    (b"words", "a.js"),
    (b"words", "a.css"),
    (b"words", "a.svg"),
    (b"words", "a.ics"),
    (b"words", "a.vcf"),
    (b"words", "a.eml"),
];
/// Those told by what is in an archive, or by its two hundredth byte.
const DOCUMENTS: &[&str] = &[
    "Word document",
    "Excel file",
    "PowerPoint file",
    "e-book",
    "OpenDocument text",
    "OpenDocument sheet",
    "OpenDocument slides",
    "tar archive",
];

#[test]
fn everything_a_card_says_has_its_korean() {
    let korean = |text: &str| {
        text.chars()
            .any(|letter| ('\u{ac00}'..='\u{d7a3}').contains(&letter))
    };
    let called = |&(head, name): &(&[u8], &str)| {
        let handed = Handed::Bytes {
            name: name.into(),
            bytes: head.into(),
        };
        handed.look().unwrap().0.called
    };
    let kinds = KINDS.iter().map(called);
    let kinds: std::collections::BTreeSet<&str> = kinds.chain(DOCUMENTS.iter().copied()).collect();
    assert_eq!(
        kinds.len(),
        KINDS.len() + DOCUMENTS.len(),
        "a kind for each: {kinds:?}"
    );
    let ((), untold) = drawn_in(true, || {
        for kind in kinds {
            let said = says(Says::Kind(kind));
            assert!(korean(&said) || kind == "PDF", "{kind}: {said}");
        }
        let told = [Told::Saved, Told::Gone, Told::NotSaved, Told::NotOpened].map(Says::Told);
        let unfit = [Unfit::Gone, Unfit::Folder, Unfit::Unreadable, Unfit::Unkept];
        let unfit = unfit.map(|why| Says::Unfit("lamps.txt", why));
        let others = [Says::Reveal, Says::Save, Says::Attach, Says::TakeBack];
        for what in told.into_iter().chain(unfit).chain(others) {
            let named = matches!(what, Says::Unfit(..));
            let said = says(what);
            assert!(korean(&said), "{said}");
            assert_eq!(said.contains("“lamps.txt”"), named, "{said}");
        }
    });
    assert!(untold.is_empty(), "no Korean for {untold:?}");
}
