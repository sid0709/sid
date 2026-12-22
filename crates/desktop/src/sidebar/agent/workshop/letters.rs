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

/// Whether the words a link is on are its address, written with or without what every address begins with.
pub(super) fn is_same_address(words: &str, address: &str) -> bool {
    let bare = |text: &str| {
        let text = text.trim().to_lowercase();
        let text = ["https://", "http://", "mailto:", "tel:"]
            .iter()
            .find_map(|start| text.strip_prefix(start))
            .unwrap_or(&text)
            .to_owned();
        text.trim_start_matches("www.")
            .trim_end_matches('/')
            .chars()
            .filter(|sign| !sign.is_whitespace())
            .collect::<String>()
    };
    let (words, address) = (bare(words), bare(address));
    words == address || (!address.is_empty() && words.contains(&address))
}
