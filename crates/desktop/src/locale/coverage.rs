//! Reads Sid's source for the English texts it writes out for a person, and says which have no
//! Korean: the texts given to `t`, `phrase`, `join` and `Text::Words`, those given as titles,
//! details, labels and placeholders to the parts of the Settings pages (`row`, `switch`, ...), and
//! the messages of the status line of Settings. A text Sid writes some other way (a table, a
//! constant, a text chosen at run time) is not seen here; the drawing tests of the pages see
//! those that are shown in the pages they draw.

mod args;
mod tokens;
mod written;

use std::{
    fs,
    path::{Path, PathBuf},
};

use super::ko;

use args::{all_texts, arguments, formatted, labels, texts};
use tokens::{Tok, Token, tokenize, unescape};
use written::written;

fn sources(folder: &Path, files: &mut Vec<PathBuf>) {
    let Ok(entries) = fs::read_dir(folder) else {
        return;
    };
    for entry in entries.flatten() {
        let path = entry.path();
        if path.is_dir() {
            sources(&path, files);
        } else if path.extension().is_some_and(|extension| extension == "rs") {
            files.push(path);
        }
    }
}

/// Texts that are not yet told in Korean, which other work is still writing the English of (the
/// transfer of a profile, the updates of Sid): they are put here until that work is done, and each
/// goes when it has its Korean.
const PENDING: &[&str] = &[];

/// The texts of the whole source that have no Korean: their file, line and English.
fn missing() -> Vec<String> {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("src");
    let mut files = Vec::new();
    sources(&root, &mut files);
    files.sort();
    let mut missing = Vec::new();
    for file in files {
        let relative = file
            .strip_prefix(&root)
            .unwrap()
            .to_string_lossy()
            .replace('\\', "/");
        // The tables and the tests of the languages are made of the texts, not users of them.
        if relative.starts_with("locale/") || relative == "locale.rs" {
            continue;
        }
        let settings = relative.starts_with("pages/settings/")
            && !relative.ends_with("controls.rs")
            && !relative.ends_with("text.rs")
            && !relative.ends_with("korean.rs")
            && !relative.ends_with("baseline.rs");
        let source = fs::read_to_string(&file).unwrap();
        for (line, text) in written(&source, settings) {
            let wanted = text.chars().any(|letter| letter.is_ascii_alphabetic());
            let made = text.starts_with("format!(") && text.ends_with("tell it with phrase");
            if (made || wanted && ko::word(&text).is_none()) && !PENDING.contains(&text.as_str()) {
                missing.push(format!("{relative}:{line}: {text:?}"));
            }
        }
    }
    missing
}

#[test]
fn every_text_has_its_korean() {
    let missing = missing();
    assert!(
        missing.is_empty(),
        "{} texts have no Korean (add them to locale/ko/*):\n{}",
        missing.len(),
        missing.join("\n")
    );
}

#[test]
fn the_source_is_read_for_the_texts_it_writes() {
    let source = r##"
        let a = t("One");
        let b = phrase(if n == 1 { "Two {}" } else { "Twos {}" }, &[&n]);
        let c = row("Three", &format!("{x}%"), &switch("key", "back", "Four", on));
        let h = row("Flag", &format!("{} bookmarks", n), "");
        let d = segment("k", "b", "Five", &[("x", "Six"), ("y", "Seven")], s, false);
        let e = join(&["Eight.", "Nine."]);
        let f = Text::Words("Ten");
        pages.status("Eleven", false);
        let g = r#"Twelve"#; // t("not this")
        #[cfg(test)]
        mod tests { fn x() { t("nor this"); } }
    "##;
    let found: Vec<String> = written(source, true)
        .into_iter()
        .map(|(_, text)| text)
        .collect();
    assert_eq!(
        found,
        [
            "One",
            "Two {}",
            "Twos {}",
            "Three",
            "Four",
            "Flag",
            "format!(\"{} bookmarks\"): tell it with phrase",
            "Five",
            "Six",
            "Seven",
            "Eight.",
            "Nine.",
            "Ten",
            "Eleven"
        ]
    );
}
