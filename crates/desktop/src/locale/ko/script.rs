//! Korean for the text the scripts Sid writes into pages show: the bar of reading a page aloud
//! (`window/context_page/read_aloud.js`) is the one that has any now.
//!
//! The script is written in English, so when it is run in Korean its source is changed first: each
//! pair below is the content of one JavaScript string literal, copied from the source exactly as it
//! is written (a `${title}` stays as it is, a text built with `+` is listed piece by piece), and
//! its Korean. The Korean has no quote, backslash or line break (it goes between the same quotes)
//! and keeps every `${...}` of its English, in the order the sentence needs.
//!
//! Only what a person reads is listed. What a script compares or sends is never listed: changing
//! that would break the page.

/// The English content of a script's string literal, and its Korean.
pub(super) const WORDS: &[(&str, &str)] = &[
    // read_aloud.js (a page's menu item Read Aloud): the bar and its alerts.
    (
        "Reading aloud is not available in this build.",
        "이 빌드에서는 소리 내어 읽기를 사용할 수 없습니다.",
    ),
    (
        "There is no text on this page to read aloud.",
        "이 페이지에는 소리 내어 읽을 텍스트가 없습니다.",
    ),
    ("Reading aloud", "소리 내어 읽는 중"),
    ("Pause", "일시정지"),
    ("Resume", "계속"),
    ("Stop", "중지"),
    (
        "The page could not be read aloud (",
        "페이지를 소리 내어 읽을 수 없습니다 (",
    ),
];

/// The Korean for the content of a script's string literal.
pub(super) fn word(english: &str) -> Option<&'static str> {
    WORDS
        .iter()
        .find(|(key, _)| *key == english)
        .map(|(_, korean)| *korean)
}

#[cfg(test)]
mod tests {
    use super::{WORDS, word};

    /// Every script that is run in Korean.
    const SCRIPTS: [&str; 1] = [include_str!("../../window/context_page/read_aloud.js")];

    /// The `${...}` expressions of a text, in the order they come.
    fn expressions(text: &str) -> Vec<&str> {
        let mut found = Vec::new();
        let mut rest = text;
        while let Some(start) = rest.find("${") {
            let mut depth = 0;
            let mut end = None;
            for (at, character) in rest[start..].char_indices() {
                match character {
                    '{' => depth += 1,
                    '}' => {
                        depth -= 1;
                        if depth == 0 {
                            end = Some(start + at + 1);
                            break;
                        }
                    }
                    _ => {}
                }
            }
            let Some(end) = end else { break };
            found.push(&rest[start..end]);
            rest = &rest[end..];
        }
        found
    }

    #[test]
    fn no_english_is_listed_twice() {
        for (at, (english, _)) in WORDS.iter().enumerate() {
            assert!(
                WORDS[..at].iter().all(|(earlier, _)| earlier != english),
                "{english:?} is listed twice"
            );
        }
    }

    #[test]
    fn korean_fits_between_the_quotes_of_its_string() {
        for (english, korean) in WORDS {
            assert!(!korean.is_empty(), "{english:?} has no Korean");
            for forbidden in ['\'', '"', '`', '\\', '\n', '\r'] {
                assert!(
                    !korean.contains(forbidden),
                    "the Korean of {english:?} has {forbidden:?}: {korean:?}"
                );
            }
        }
    }

    #[test]
    fn korean_keeps_the_expressions_of_its_english() {
        for (english, korean) in WORDS {
            let mut wanted = expressions(english);
            let mut found = expressions(korean);
            wanted.sort_unstable();
            found.sort_unstable();
            assert_eq!(
                wanted, found,
                "the Korean of {english:?} has other ${{}} parts"
            );
        }
    }

    #[test]
    fn every_english_is_a_string_of_a_script() {
        let stale: Vec<_> = WORDS
            .iter()
            .map(|(english, _)| *english)
            .filter(|english| {
                !SCRIPTS.iter().any(|script| {
                    ['\'', '"', '`']
                        .into_iter()
                        .any(|quote| script.contains(&format!("{quote}{english}{quote}")))
                })
            })
            .collect();
        assert!(stale.is_empty(), "no script has a string for {stale:?}");
    }

    #[test]
    fn what_the_scripts_compare_stays_english() {
        // A string a script is seen comparing or looking up somewhere is not listed.
        for (english, _) in WORDS {
            for script in SCRIPTS {
                for quote in ['\'', '"', '`'] {
                    for before in [
                        "=== ",
                        "!== ",
                        "== ",
                        "!= ",
                        ".includes(",
                        ".has(",
                        ".get(",
                        ".startsWith(",
                        ".endsWith(",
                        "case ",
                    ] {
                        let used = format!("{before}{quote}{english}{quote}");
                        assert!(!script.contains(&used), "a script compares {used}");
                    }
                }
            }
        }
    }

    #[test]
    fn a_word_is_found_by_its_whole_english() {
        assert_eq!(word("Pause"), Some("일시정지"));
        assert_eq!(word("Paus"), None);
        assert_eq!(word("Something new"), None);
    }
}
