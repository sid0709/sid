//! The letters of a document as they are read: what separates words, signs that stand for several letters, and whether they
//! are letters at all.

/// Whether a unit of a page's string is between words: a space of any kind, a sign that steers a printer, or the sign that
/// stands where a picture does.
pub(super) fn is_gap(unit: u16) -> bool {
    char::from_u32(u32::from(unit)).is_some_and(|sign| {
        sign.is_whitespace()
            || sign.is_control()
            || matches!(sign, '\u{FFFC}' | '\u{200B}' | '\u{FEFF}')
    })
}

/// A word without the signs that a search for it would miss: those that stand for two or three letters in fine print, the
/// shapes Arabic letters take beside each other, and a letter of Greenland that looks like a Russian one, which programs
/// take for it when a font draws both alike.
pub(super) fn plain(word: &str) -> String {
    let word = if word
        .chars()
        .any(|letter| ('\u{400}'..='\u{52F}').contains(&letter))
    {
        &word.replace('\u{138}', "\u{43A}")
    } else {
        word
    };
    let joined = |sign: char| matches!(sign, '\u{FB00}'..='\u{FB06}' | '\u{FB13}'..='\u{FDFB}' | '\u{FE70}'..='\u{FEFC}');
    if !word.contains(joined) {
        return word.to_owned();
    }
    let kept = icu_normalizer::ComposingNormalizerBorrowed::new_nfkc();
    word.chars()
        .map(|sign| {
            if joined(sign) {
                kept.normalize(sign.encode_utf8(&mut [0; 4])).into_owned()
            } else {
                sign.to_string()
            }
        })
        .collect()
}

/// The words with each letter as one sign: a program may write a Korean letter in the parts it is made of.
pub(super) fn composed(words: &str) -> String {
    icu_normalizer::ComposingNormalizerBorrowed::new_nfc()
        .normalize(words)
        .into_owned()
}

/// Whether these are words a person reads. A font that keeps to itself which letter each of its signs is gives signs that
/// no language has.
pub(super) fn are_words<'a>(words: impl Iterator<Item = &'a str>) -> bool {
    let (mut signs, mut odd) = (0, 0);
    for sign in words.flat_map(str::chars) {
        signs += 1;
        odd +=
            usize::from(matches!(sign, '\u{FFFD}' | '\u{E000}'..='\u{F8FF}') || sign.is_control());
    }
    odd * 3 <= signs
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A search for a word finds it however the document draws it.
    #[test]
    fn a_word_is_the_letters_it_is_made_of() {
        for (drawn, plain_word) in [
            ("\u{FB01}nance", "finance"),
            ("o\u{FB03}ce", "office"),
            (
                "\u{FEE3}\u{FEDC}\u{FE98}\u{FE90}",
                "\u{645}\u{643}\u{62A}\u{628}",
            ),
            // The letter of Greenland is meant in a word of its own language, and never in a Russian one.
            ("\u{138}\u{430}\u{43A}", "\u{43A}\u{430}\u{43A}"),
            ("illo\u{138}", "illo\u{138}"),
            // A fraction, a power and a wide letter are what they are.
            ("x\u{B2}", "x\u{B2}"),
            ("\u{FF21}", "\u{FF21}"),
        ] {
            assert_eq!(plain(drawn), plain_word, "{drawn}");
        }
        assert_eq!(composed("\u{1112}\u{1161}\u{11AB}"), "\u{D55C}");
    }

    #[test]
    fn what_shows_nothing_is_between_words() {
        for between in [
            ' ', '\u{A0}', '\n', '\u{1}', '\u{FFFC}', '\u{200B}', '\u{FEFF}',
        ] {
            assert!(is_gap(between as u16), "{between:?}");
        }
        for sign in ['a', '-', '\u{D55C}', '\u{200C}'] {
            assert!(!is_gap(sign as u16), "{sign:?}");
        }
        assert!(!is_gap(0xD83D), "half of a sign is no gap");
    }

    /// A few signs of no language are a font's bullets; more than a third of them are a font that says nothing.
    #[test]
    fn a_page_of_signs_that_no_language_has_holds_no_words() {
        assert!(are_words(
            ["\u{F0B7}", "one", "\u{F0B7}", "two"].into_iter()
        ));
        assert!(are_words(["\u{E000}ab"].into_iter()));
        assert!(!are_words(["\u{E000}\u{E001}ab"].into_iter()));
        assert!(!are_words(["\u{FFFD}\u{FFFD}"].into_iter()) && are_words([].into_iter()));
    }
}
