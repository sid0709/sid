use super::{desk, paper, read_by_seeing};
use crate::sidebar::agent::workshop::Desk;
use sid_harness::work::Workshop as _;
use std::{path::PathBuf, sync::atomic::Ordering};

struct Folder(tempfile::TempDir);

impl Folder {
    fn new() -> Self {
        Self(tempfile::tempdir().unwrap())
    }

    fn pdf(&self, pages: &[Vec<paper::Line>]) -> PathBuf {
        let file = self.0.path().join("made up.pdf");
        paper::written(&file, pages);
        file
    }

    fn by_hand(&self, bytes: &[u8]) -> PathBuf {
        let file = self.0.path().join("by hand.pdf");
        std::fs::write(&file, bytes).unwrap();
        file
    }
}

fn words(file: &std::path::Path) -> String {
    desk().read(file).unwrap().words
}

#[test]
fn the_dates_of_jobs_stand_on_their_lines_whatever_the_order_in_the_file() {
    let folder = Folder::new();
    let jobs: [paper::Line; 4] = [
        (60., 100., 12., "Keeper, Lake House"),
        (60., 118., 11., "Kept the lamps and the boats."),
        (60., 160., 12., "Hand, River Mill"),
        (60., 178., 11., "Carried sacks."),
    ];
    let dates: [paper::Line; 2] = [
        (460., 100., 12., "2019 – 2023"),
        (460., 160., 12., "2015 – 2019"),
    ];
    let read = "Keeper, Lake House\t2019 – 2023\nKept the lamps and the boats.\n\n\
                Hand, River Mill\t2015 – 2019\nCarried sacks.";
    for page in [
        [&jobs[..], &dates[..]].concat(),
        [&dates[..], &jobs[..]].concat(),
    ] {
        assert_eq!(words(&folder.pdf(&[page])), read);
    }
}

#[test]
fn the_cells_of_a_table_and_two_columns_are_read_as_a_person_reads_them() {
    let folder = Folder::new();
    let mut table = Vec::new();
    for (at, row) in [
        ["Item", "Count", "Price"],
        ["Rope", "2", "4.50"],
        ["Lamp oil", "12", "31.00"],
    ]
    .iter()
    .enumerate()
    {
        for (cell, left) in row.iter().zip([60., 250., 420.]) {
            table.push((left, 100. + 24. * at as f64, 11., *cell));
        }
    }
    assert_eq!(
        words(&folder.pdf(&[table])),
        "Item\tCount\tPrice\nRope\t2\t4.50\nLamp oil\t12\t31.00"
    );
    let left = [
        "The mill stood at the river for many",
        "years before the flood took away",
        "its wheel, one night in the spring.",
    ];
    let right = [
        "Nobody had thought of rain in that",
        "month, which was as dry as dust, so",
        "all the gates of it were open.",
    ];
    let mut columns = Vec::new();
    for at in 0..3 {
        // In the file the lines of both columns take turns, as some programs write them.
        columns.push((60., 100. + 14. * at as f64, 11., left[at]));
        columns.push((320., 100. + 14. * at as f64, 11., right[at]));
    }
    assert_eq!(
        words(&folder.pdf(&[columns])),
        format!("{}\n\n{}", left.join("\n"), right.join("\n"))
    );
}

#[test]
fn letters_of_other_scripts_come_out_as_they_are_written() {
    let folder = Folder::new();
    let page = vec![
        (60., 100., 12., "강가의 물레방아 관리인"),
        (460., 100., 12., "2019년"),
        (60., 130., 12., "川は水車小屋のそばを流れる。"),
        (60., 160., 12., "Übergröße, naïve façade, 50 €"),
        (60., 190., 12., "Мельница у реки"),
        (60., 220., 12., "الطاحونة قرب البحر"),
    ];
    let read = words(&folder.pdf(&[page]));
    for line in [
        "강가의 물레방아 관리인\t2019년",
        "川は水車小屋のそばを流れる。",
        "Übergröße, naïve façade, 50 €",
        "Мельница у реки",
        "الطاحونة قرب البحر",
    ] {
        assert!(
            read.lines().any(|read| read == line),
            "{line} is not in {read}"
        );
    }
}

#[test]
fn a_long_document_is_read_whole_and_its_pages_are_told_apart() {
    let folder = Folder::new();
    let lines: Vec<Vec<String>> = (0..220)
        .map(|page| {
            (0..45)
                .map(|line| format!("Line {line} of sheet {page} tells of the river."))
                .collect()
        })
        .collect();
    let page = |lines: &'static [String]| {
        lines
            .iter()
            .enumerate()
            .map(|(at, line)| (60., 60. + 16. * at as f64, 11., line.as_str()))
            .collect()
    };
    let lines: &'static [Vec<String>] = lines.leak();
    let pages: Vec<Vec<paper::Line>> = lines.iter().map(|lines| page(lines)).collect();
    let read = desk().read(&folder.pdf(&pages)).unwrap();
    assert_eq!(read.pages, 220);
    for (at, lines) in lines.iter().enumerate() {
        let page = format!("[page {} of 220]\n{}", at + 1, lines.join("\n"));
        assert!(read.words.contains(&page), "page {} is not whole", at + 1);
    }
    assert!(
        read.words
            .ends_with("Line 44 of sheet 219 tells of the river.")
    );
}

#[test]
fn a_scan_has_no_words_and_a_page_that_is_one_says_so() {
    let folder = Folder::new();
    let scan = desk().read(&folder.pdf(&[vec![], vec![]])).unwrap();
    assert_eq!((scan.words.as_str(), scan.pages), ("", 2));
    let mixed = words(&folder.pdf(&[
        vec![(60., 100., 12., "A letter")],
        vec![],
        vec![(60., 100., 12., "Its end")],
    ]));
    assert_eq!(
        mixed,
        "[page 1 of 3]\nA letter\n\n[page 2 of 3: no words, but it shows something that is no words here, such as a scan, a \
         picture or a drawing]\n\n[page 3 of 3]\nIts end"
    );
    // A picture under a line of words, on a page of its own; and pages that show nothing but words, or nothing.
    let picture = "0.2 0.2 0.3 rg 80 200 400 500 re f\n0 g\n";
    let one = words(&folder.by_hand(&paper::by_hand(
        &format!("{picture}{}", paper::words(60., 750., "Scanned 12 May")),
        "",
    )));
    assert!(
        one.starts_with("Scanned 12 May\n\n[Besides these words it shows something"),
        "{one}"
    );
    let bare = words(&folder.by_hand(&paper::by_hand(
        &paper::words(60., 750., "Scanned 12 May"),
        "",
    )));
    assert_eq!(bare, "Scanned 12 May");
    let ruled = format!(
        "{}0.5 w 60 740 m 540 740 l S\n",
        paper::words(60., 750., "Scanned 12 May")
    );
    assert_eq!(
        words(&folder.by_hand(&paper::by_hand(&ruled, ""))),
        "Scanned 12 May",
        "a line is no picture"
    );
}

/// A font may keep to itself which letters its signs are: what comes out of it is no word, and the page has to be looked at.
#[test]
fn signs_that_no_language_has_are_no_words() {
    let folder = Folder::new();
    let drawing = paper::words(60., 750., "Scanned 12 May");
    let read = |first: char| {
        let file = folder.by_hand(&paper::in_letters_from(first, &drawing));
        desk().read(&file).unwrap()
    };
    assert_eq!(read(' ').words, "Scanned 12 May");
    let kept = read('\u{E020}');
    assert_eq!((kept.words.as_str(), kept.pages), ("", 1));
}

#[test]
fn a_page_shown_turned_or_cut_is_looked_at_as_it_is_shown() {
    let folder = Folder::new();
    // On a page that is shown turned, its words still cover the place where they are drawn: nothing else is there.
    let words_only: String = (0..12)
        .map(|at| {
            paper::words(
                60.,
                700. - 40. * f64::from(at),
                "WWWWWWWWWWWWWWWWWWWWWWWWWWWW",
            )
        })
        .collect();
    for turned in [0, 90, 180, 270] {
        let page = paper::by_hand(&words_only, &format!("/Rotate {turned}"));
        assert!(
            !words(&folder.by_hand(&page)).contains("Besides"),
            "turned by {turned}"
        );
    }
    let cut = paper::by_hand(&words_only, "/CropBox[50 200 500 800]");
    assert!(!words(&folder.by_hand(&cut)).contains("Besides"));
    // Only a corner of the page is shown, far from where its places are counted from.
    let corner: String = (0..12)
        .map(|at| paper::words(310., 800. - 32. * f64::from(at), "WWWWWWWWWWWWWWWWWWWW"))
        .collect();
    for turned in [0, 90] {
        let page = format!("/CropBox[300 400 595 842]/Rotate {turned}");
        let read = words(&folder.by_hand(&paper::by_hand(&corner, &page)));
        assert!(read.contains("WWWW") && !read.contains("Besides"), "{read}");
    }
}

#[test]
fn a_locked_a_broken_and_an_empty_pdf_say_what_they_are() {
    let folder = Folder::new();
    let file = folder.pdf(&[vec![(60., 100., 12., "A letter")]]);
    let shut = folder.0.path().join("locked.pdf");
    paper::locked(&file, &shut);
    let why = |file: &PathBuf| desk().read(file).unwrap_err();
    assert_eq!(
        why(&shut),
        "The PDF is locked with a password, and cannot be read without it."
    );
    assert_eq!(desk().draw(&shut, 1).unwrap_err(), why(&shut));
    let broken = folder.by_hand(b"%PDF-1.7\nnothing of what a PDF is made of");
    assert_eq!(why(&broken), "The PDF is broken: it cannot be opened.");
    let none = folder.by_hand(b"");
    assert!(desk().read(&none).is_err());
    let why = |number: usize| desk().draw(&file, number).unwrap_err();
    assert_eq!(why(0), "There is no page 0: the PDF has 1 page.");
    let two = folder.pdf(&[vec![], vec![]]);
    let why = desk().draw(&two, 3).unwrap_err();
    assert_eq!(why, "There is no page 3: the PDF has 2 pages.");
    assert!(desk().read(&folder.0.path().join("not there.pdf")).is_err());
}

#[test]
fn what_was_filled_in_noted_and_linked_is_read_with_the_words() {
    let folder = Folder::new();
    let mark = |rest: &str| format!("<</Type/Annot/F 4{rest}>>");
    let marks = [
        mark("/Subtype/Widget/FT/Tx/T(name)/V(Ada River)/Rect[150 738 300 754]"),
        mark(
            "/Subtype/Widget/FT/Btn/T(yes)/V/On/AS/On/Rect[60 700 72 712]/AP<</N<</On<<>>/Off<<>>>>>>",
        ),
        mark(
            "/Subtype/Widget/FT/Btn/T(no)/V/Off/AS/Off/Rect[60 680 72 692]/AP<</N<</On<<>>/Off<<>>>>>>",
        ),
        mark("/Subtype/FreeText/Contents(typed on)/DA(/Helv 11 Tf)/Rect[60 640 200 655]"),
        mark("/Subtype/Text/Contents(Is this so?)/Rect[60 600 80 620]"),
        mark("/Subtype/Link/Rect[60 560 200 575]/A<</S/URI/URI(https://example.com/house)>>"),
        mark("/Subtype/Link/Rect[60 540 200 555]/A<</S/URI/URI(https://example.com/mill)>>"),
        // A link over two lines is two of them; a button to press and the window of a note say nothing of their own.
        mark("/Subtype/Link/Rect[60 500 200 515]/A<</S/URI/URI(https://example.com/long)>>"),
        mark("/Subtype/Link/Rect[60 480 200 495]/A<</S/URI/URI(https://example.com/long)>>"),
        mark("/Subtype/Widget/FT/Btn/Ff 65536/T(send)/V(pressed)/Rect[60 440 120 455]"),
        mark("/Subtype/Popup/Contents(Is this so?)/Rect[60 400 200 430]"),
        "<</Type/Annot/Subtype/Widget/FT/Tx/F 2/T(hidden)/V(not seen)/Rect[300 738 400 754]>>"
            .to_owned(),
    ];
    let page: String = [
        (60., 742., "Name:"),
        (80., 702., "I agree"),
        (80., 682., "I do not"),
        (60., 563., "The house"),
        (60., 543., "example.com/mill"),
        (60., 503., "A name over"),
        (60., 483., "two lines"),
    ]
    .into_iter()
    .map(|(left, bottom, words)| paper::words(left, bottom, words))
    .collect();
    let read = words(&folder.by_hand(&paper::by_hand(
        &page,
        &format!("/Annots[{}]", marks.concat()),
    )));
    let lines: Vec<&str> = read.lines().filter(|line| !line.is_empty()).collect();
    assert_eq!(
        lines,
        [
            "Name:\tAda River",
            "[x] I agree",
            "[ ] I do not",
            "typed on",
            "[note: Is this so?]",
            "The house (https://example.com/house)",
            "example.com/mill",
            "A name over",
            "two lines (https://example.com/long)"
        ]
    );
}

#[test]
fn a_run_that_is_stopped_reads_no_further() {
    let folder = Folder::new();
    let desk: Desk = desk();
    desk.stopped.store(true, Ordering::Relaxed);
    let file = folder.pdf(&[vec![(60., 100., 12., "A letter")]]);
    assert_eq!(desk.read(&file).unwrap_err(), "It was stopped.");
}

#[test]
fn a_drawn_page_has_its_size_and_is_not_blank() {
    let folder = Folder::new();
    let file = folder.pdf(&[vec![(60., 100., 24., "A letter")], vec![]]);
    let first = read_by_seeing(&desk().draw(&file, 1).unwrap());
    assert_eq!((first.width(), first.height()), (1_131, 1_600));
    let dark = |picture: &image::RgbImage| picture.pixels().filter(|pixel| pixel[0] < 128).count();
    // The words are at the top left, and nothing is under them.
    let top = image::imageops::crop_imm(&first, 0, 0, 1_131, 400).to_image();
    assert!(dark(&top) > 500, "{}", dark(&top));
    assert_eq!(dark(&top), dark(&first));
    let second = read_by_seeing(&desk().draw(&file, 2).unwrap());
    assert!(dark(&second) > 500_000);
    assert_eq!(
        desk().draw(&file, 3).unwrap_err(),
        "There is no page 3: the PDF has 2 pages."
    );
    assert_eq!(
        desk().draw(&file, 0).unwrap_err(),
        "There is no page 0: the PDF has 2 pages."
    );
    // A page that is shown turned is drawn turned.
    let turned = folder.by_hand(&paper::by_hand(
        &paper::words(60., 750., "A letter"),
        "/Rotate 90",
    ));
    let turned = read_by_seeing(&desk().draw(&turned, 1).unwrap());
    assert_eq!((turned.width(), turned.height()), (1_600, 1_131));
}
