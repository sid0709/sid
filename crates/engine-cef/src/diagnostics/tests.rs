use std::fs;

use super::{Log, WIDTH, clean, files};

#[test]
fn a_line_is_one_short_row() {
    assert_eq!(clean("  two\nlines\tand tabs  "), "two lines and tabs");
    let long = "x".repeat(WIDTH * 2);
    let cut = clean(&long);
    assert_eq!(cut.chars().count(), WIDTH + 3);
    assert!(cut.ends_with("..."));
    // A cut falls between characters, never inside one.
    let wide = "한".repeat(WIDTH * 2);
    assert!(clean(&wide).starts_with('한'));
    assert_eq!(clean(&wide).chars().count(), WIDTH + 3);
}

#[test]
fn the_logs_of_the_last_launches_are_kept() {
    let directory = tempfile::tempdir().unwrap();
    let write = |generation: usize, text: &str| {
        fs::write(files::path(directory.path(), "debug", generation), text).unwrap();
    };
    write(0, "third launch");
    write(1, "second launch");
    write(2, "first launch");
    files::rotate(directory.path(), "debug", 2);
    let read = |generation: usize| {
        fs::read_to_string(files::path(directory.path(), "debug", generation)).ok()
    };
    assert_eq!(read(0), None, "the name is free for the new launch");
    assert_eq!(read(1).as_deref(), Some("third launch"));
    assert_eq!(read(2).as_deref(), Some("second launch"));
    assert_eq!(read(3), None, "the oldest past what is kept is dropped");
    // With nothing there yet, nothing is made.
    files::rotate(directory.path(), "diagnostics", 5);
    assert!(!files::path(directory.path(), "diagnostics", 1).exists());
}

#[test]
fn each_line_says_when_and_a_full_log_starts_again() {
    let directory = tempfile::tempdir().unwrap();
    let mut log = Log::open(directory.path(), 300);
    log.write("window", "0x2d6e is in no Space");
    let first = fs::read_to_string(files::path(directory.path(), "diagnostics", 0)).unwrap();
    let lines: Vec<&str> = first.lines().collect();
    assert!(lines[0].starts_with(&format!(
        "Sid {} diagnostics, process ",
        env!("CARGO_PKG_VERSION")
    )));
    assert!(lines[0].contains(" local time (UTC"), "{}", lines[0]);
    // `22:08:58.199 +0.000 window: ...`: the local time, then the seconds since launch.
    let words: Vec<&str> = lines[1].splitn(3, ' ').collect();
    assert_eq!(words[0].len(), "22:08:58.199".len(), "{}", lines[1]);
    assert!(words[1].starts_with('+'), "{}", lines[1]);
    assert_eq!(words[2], "window: 0x2d6e is in no Space");
    for index in 0..20 {
        log.write("menu", &format!("line {index} of a long run"));
    }
    let now = fs::read_to_string(files::path(directory.path(), "diagnostics", 0)).unwrap();
    assert!(
        now.lines()
            .next()
            .unwrap()
            .ends_with("continued from diagnostics.1.log")
    );
    assert!(
        now.len() as u64 <= 300 + 200,
        "a full log starts again: {} bytes",
        now.len()
    );
    // The part before is kept, a generation older each time the log starts again.
    let kept: String = (1..=super::KEEP)
        .filter_map(|generation| {
            fs::read_to_string(files::path(directory.path(), "diagnostics", generation)).ok()
        })
        .collect();
    assert!(kept.contains("window: 0x2d6e is in no Space"));
    assert!(kept.contains("menu: line 0 of a long run"));
}
