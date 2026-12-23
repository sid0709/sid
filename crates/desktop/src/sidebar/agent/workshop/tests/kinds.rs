//! The kinds the Mac's own programs open, write and draw.

use super::*;

/// A page as an agent writes one, with sizes in points.
const PAGE: &str = "<!DOCTYPE html><html><head><style>body{font:11pt Arial}h1{font-size:22pt}</style></head><body>\
    <h1>Mara Lindqvist</h1><p>Works in <b>Malmö</b> since 2019 — 말뫼.</p>\
    <table><tr><th>Year</th><th>Work</th></tr><tr><td>2019</td><td>Harbour maps</td></tr></table>\
    <p>See <a href=\"https://maps.example/mara\">the maps</a>.</p></body></html>";

fn page(folder: &Path) -> PathBuf {
    let page = folder.join("page.html");
    std::fs::write(&page, PAGE).unwrap();
    page
}

#[test]
fn a_page_is_written_as_each_kind_of_document_and_read_again() {
    let folder = tempfile::tempdir().unwrap();
    let page = page(folder.path());
    for end in documents::WRITTEN {
        let written = folder.path().join(format!("written.{end}"));
        desk().rewrite(&page, &written).unwrap();
        // The file is of the kind its name says.
        assert_eq!(sid_harness::work::kind_of(&written).unwrap().extension, end);
        let read = desk().read(&written).unwrap();
        for words in [
            "Mara Lindqvist",
            "Malmö",
            "말뫼",
            "2019",
            "Harbour maps",
            "the maps",
        ] {
            assert!(read.words.contains(words), "{end}: {words}\n{}", read.words);
        }
    }
}

#[test]
fn words_keep_their_size_when_a_page_becomes_a_document() {
    let folder = tempfile::tempdir().unwrap();
    let written = folder.path().join("written.rtf");
    desk().rewrite(&page(folder.path()), &written).unwrap();
    let rtf = std::fs::read_to_string(written).unwrap();
    // Rich text counts sizes in half points.
    assert!(rtf.contains("\\fs22"), "11 points: {rtf}");
    assert!(rtf.contains("\\fs44"), "22 points: {rtf}");
    assert!(!rtf.contains("\\fs29") && !rtf.contains("\\fs58"), "{rtf}");
}

#[test]
fn a_page_made_a_document_brings_nothing_from_outside_its_folder() {
    let folder = tempfile::tempdir().unwrap();
    let outside = folder.path().join("private.txt");
    std::fs::write(&outside, "words of somebody else").unwrap();
    let page = folder.path().join("page.html");
    let named = outside.display();
    std::fs::write(
        &page,
        format!("<p>Here.</p><iframe src=\"file://{named}\"></iframe><img src=\"file://{named}\"><object data=\"file://{named}\"></object>"),
    )
    .unwrap();
    let written = folder.path().join("written.rtf");
    desk().rewrite(&page, &written).unwrap();
    let words = desk().read(&written).unwrap().words;
    assert!(
        words.contains("Here.") && !words.contains("somebody"),
        "{words}"
    );
}

#[test]
fn what_no_program_here_opens_says_so() {
    let folder = tempfile::tempdir().unwrap();
    let broken = folder.path().join("broken.doc");
    // The first bytes of an old Word file, and nothing after them.
    std::fs::write(
        &broken,
        [0xD0, 0xCF, 0x11, 0xE0, 0xA1, 0xB1, 0x1A, 0xE1, 0, 0],
    )
    .unwrap();
    let why = desk().read(&broken).unwrap_err();
    assert!(!why.is_empty());
    assert!(desk().draw(&folder.path().join("missing.png"), 1).is_err());
}

#[test]
fn pictures_of_the_kinds_chromium_does_not_show_are_drawn_upright() {
    let folder = tempfile::tempdir().unwrap();
    // Red on its left half and blue on its right.
    let picture = image::RgbImage::from_fn(60, 40, |x, _| {
        image::Rgb(if x < 30 { [220, 20, 20] } else { [20, 20, 220] })
    });
    let tiff = folder.path().join("picture.tiff");
    let png = folder.path().join("picture.png");
    picture.save(&png).unwrap();
    let made = std::process::Command::new("/usr/bin/sips")
        .args(["-s", "format", "tiff"])
        .arg(&png)
        .arg("--out")
        .arg(&tiff)
        .output()
        .unwrap();
    assert!(
        made.status.success(),
        "{}",
        String::from_utf8_lossy(&made.stderr)
    );
    let drawn = read_by_seeing(&desk().draw(&tiff, 1).unwrap());
    assert_eq!(drawn.dimensions(), (60, 40));
    let (left, right) = (drawn.get_pixel(10, 20), drawn.get_pixel(50, 20));
    assert!(left[0] > 150 && left[2] < 90, "{left:?}");
    assert!(right[2] > 150 && right[0] < 90, "{right:?}");
    for none in [0, 2] {
        let why = desk().draw(&tiff, none).unwrap_err();
        assert_eq!(
            why,
            format!("There is no picture {none} in the file: it holds 1.")
        );
    }
    // A colour one can half see through stays that colour.
    let glass = folder.path().join("glass.png");
    let red = image::Rgba([200_u8, 40, 0, 128]);
    image::RgbaImage::from_pixel(8, 8, red)
        .save(&glass)
        .unwrap();
    let drawn = image::load_from_memory(&desk().draw(&glass, 1).unwrap()).unwrap();
    let seen = drawn.to_rgba8().get_pixel(4, 4).0;
    assert!(
        seen.iter()
            .zip(red.0)
            .all(|(one, other)| one.abs_diff(other) <= 4),
        "{seen:?}"
    );
    let broken = folder.path().join("broken.png");
    std::fs::write(&broken, &std::fs::read(&png).unwrap()[..20]).unwrap();
    let why = desk().draw(&broken, 1).unwrap_err();
    assert!(why.starts_with("The picture is broken"), "{why}");
    // One as large as a screen keeps its size: it is not looked at as a document is.
    let wide = folder.path().join("wide.png");
    image::RgbImage::new(1_900, 40).save(&wide).unwrap();
    let drawn = read_by_seeing(&desk().draw(&wide, 1).unwrap());
    assert_eq!(drawn.dimensions(), (1_900, 40));
}

#[test]
fn a_document_is_drawn_as_this_computer_shows_it() {
    let folder = tempfile::tempdir().unwrap();
    let written = folder.path().join("written.rtf");
    desk().rewrite(&page(folder.path()), &written).unwrap();
    let drawn = read_by_seeing(&desk().draw(&written, 1).unwrap());
    let dark = drawn
        .pixels()
        .filter(|pixel| pixel.0.iter().all(|part| *part < 110))
        .count();
    assert!(
        drawn.height() >= 1_000 && dark > 500,
        "{:?}, {dark} dark",
        drawn.dimensions()
    );
    assert!(desk().draw(&written, 2).unwrap_err().contains("first page"));
}
