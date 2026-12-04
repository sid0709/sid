//! How the vault compares words: the way the Finder does, with case and accents set aside, and
//! names sorted so that "Stack 2" comes before "Stack 10".

use std::cmp::Ordering;

use icu_normalizer::DecomposingNormalizerBorrowed;

fn is_diacritic(c: char) -> bool {
    matches!(c,
        '\u{0300}'..='\u{036F}'
        | '\u{1AB0}'..='\u{1AFF}'
        | '\u{1DC0}'..='\u{1DFF}'
        | '\u{20D0}'..='\u{20FF}'
        | '\u{FE20}'..='\u{FE2F}')
}

/// The character without its accents. A character whose decomposition is not a letter with marks
/// (a Hangul syllable, a kana with a voicing mark) stays whole.
fn bare(c: char) -> Option<char> {
    if is_diacritic(c) {
        return None;
    }
    if c.is_ascii() {
        return Some(c);
    }
    let mut parts = DecomposingNormalizerBorrowed::new_nfd().normalize_iter(std::iter::once(c));
    let first = parts.next()?;
    let mut marked = false;
    for part in parts {
        if !is_diacritic(part) {
            return Some(c);
        }
        marked = true;
    }
    Some(if marked { first } else { c })
}

/// Lowercase, with the accents taken off.
pub fn fold(text: &str) -> String {
    text.chars()
        .filter_map(bare)
        .flat_map(char::to_lowercase)
        .collect()
}

/// Lowercase in one canonical spelling: names that differ only in case, or in how an accented
/// letter is spelled, are one name on the person's disk.
pub fn key(text: &str) -> String {
    DecomposingNormalizerBorrowed::new_nfd()
        .normalize_iter(text.chars())
        .flat_map(char::to_lowercase)
        .collect()
}

#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
enum Class {
    Space,
    Symbol,
    Digit,
    Letter,
}

fn class(c: char) -> Class {
    if c.is_whitespace() {
        Class::Space
    } else if c.is_numeric() {
        Class::Digit
    } else if c.is_alphabetic() {
        Class::Letter
    } else {
        Class::Symbol
    }
}

/// The order the Finder lists names in: letters whatever their case and accents, numbers by their
/// value, spaces and signs before digits and digits before letters.
pub fn natural_cmp(a: &str, b: &str) -> Ordering {
    let left: Vec<char> = fold(a).chars().collect();
    let right: Vec<char> = fold(b).chars().collect();
    let (mut i, mut j) = (0, 0);
    while i < left.len() && j < right.len() {
        let (x, y) = (left[i], right[j]);
        if x.is_ascii_digit() && y.is_ascii_digit() {
            let end = |chars: &[char], from: usize| {
                chars[from..]
                    .iter()
                    .position(|c| !c.is_ascii_digit())
                    .map_or(chars.len(), |length| from + length)
            };
            let (m, n) = (end(&left, i), end(&right, j));
            let value = |chars: &[char]| {
                chars
                    .iter()
                    .copied()
                    .skip_while(|c| *c == '0')
                    .collect::<Vec<_>>()
            };
            let (p, q) = (value(&left[i..m]), value(&right[j..n]));
            let order = p.len().cmp(&q.len()).then_with(|| p.cmp(&q));
            if order != Ordering::Equal {
                return order;
            }
            (i, j) = (m, n);
            continue;
        }
        let order = class(x).cmp(&class(y)).then(x.cmp(&y));
        if order != Ordering::Equal {
            return order;
        }
        i += 1;
        j += 1;
    }
    (left.len() - i)
        .cmp(&(right.len() - j))
        // Names alike but for accents or case: the plain, lowercase one first.
        .then_with(|| key(a).cmp(&key(b)))
        .then_with(|| b.cmp(a))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn accents_and_case_are_set_aside() {
        assert_eq!(fold("Résumé ÉCOLE"), "resume ecole");
        assert_eq!(fold("Re\u{301}sume\u{301}"), "resume");
        assert_eq!(fold("한국어 이력서"), "한국어 이력서");
        assert_eq!(fold("がくせい"), "がくせい");
        assert_eq!(key("Résumé.PDF"), key("Re\u{301}sume\u{301}.pdf"));
    }

    #[test]
    fn names_sort_the_way_the_finder_sorts_them() {
        let mut names = vec![
            "Stack 10", "stack 2", "Stack 1", "_drafts", "2024", "Éclair", "eclair 2", "Zed",
        ];
        names.sort_by(|a, b| natural_cmp(a, b));
        assert_eq!(
            names,
            [
                "_drafts", "2024", "Éclair", "eclair 2", "Stack 1", "stack 2", "Stack 10", "Zed"
            ]
        );
        assert_eq!(natural_cmp("a", "A"), Ordering::Less);
    }
}
