//! What a memo of a vault file may be: one short plain line. A model writes it from a document, or
//! the person types it, and it is shown in the standing instruction of every run. A document can
//! say anything, so a memo is cut down to what cannot do harm there: one line of at most 200
//! characters, with no quote mark that could close the quotes it is shown in, no markdown, no
//! e-mail address and no long number (a telephone number, an identity number, an account), whoever
//! wrote it. It is applied where the memo is written (`analyze`) and again where it is read (the
//! loader), so a vault edited by hand, or by an older build, is held to the same.

use crate::names::LONGEST_MEMO;

/// A memo as the vault keeps and shows it: one plain line, with nothing in it the person would
/// not want a page's form, or a model's next step, to be handed.
pub fn clean_memo(text: &str) -> String {
    let line = text.split_whitespace().collect::<Vec<_>>().join(" ");
    let mut plain = String::with_capacity(line.len());
    for ch in line.chars() {
        match ch {
            // Markdown's marks, and what could pass for the end of the data it is shown as.
            '*' | '`' | '\\' | '<' | '>' => {}
            // The memo is shown in double quotes: none inside it.
            '"' | '“' | '”' | '„' | '«' | '»' => plain.push('\''),
            other => plain.push(other),
        }
    }
    let plain = mask_numbers(&mask_emails(&plain));
    // A heading's or a list's mark in front, and quotes round the whole.
    let plain = plain.trim_start_matches(['#', '-', '•', ' ']);
    let plain = plain
        .strip_prefix('\'')
        .and_then(|rest| rest.strip_suffix('\''))
        .unwrap_or(plain)
        .trim();
    cut_at_word(plain, LONGEST_MEMO)
}

/// Every word that is an e-mail address, as `[e-mail]`.
fn mask_emails(text: &str) -> String {
    text.split(' ')
        .map(|word| {
            let core = word.trim_matches(|c: char| !c.is_alphanumeric() && c != '@');
            match core.split_once('@') {
                Some((name, host))
                    if !name.is_empty()
                        && host.contains('.')
                        && !host.starts_with('.')
                        && !host.ends_with('.') =>
                {
                    word.replace(core, "[e-mail]")
                }
                _ => word.to_owned(),
            }
        })
        .collect::<Vec<_>>()
        .join(" ")
}

/// Every long number, as `[number]`: six digits in a row, or nine in all with the spaces, dashes,
/// dots and brackets of a telephone number or an identity number between them. A range of years
/// ("2016 - 2023": eight digits, in groups of four) and a date are not.
fn mask_numbers(text: &str) -> String {
    let chars: Vec<char> = text.chars().collect();
    let mut out = String::with_capacity(text.len());
    let mut at = 0;
    while at < chars.len() {
        let starts = chars[at].is_ascii_digit()
            || (chars[at] == '+' && chars.get(at + 1).is_some_and(char::is_ascii_digit));
        if !starts {
            out.push(chars[at]);
            at += 1;
            continue;
        }
        let (mut digits, mut group, mut longest, mut end, mut next) = (0, 0, 0, at, at);
        while next < chars.len() {
            let c = chars[next];
            if c.is_ascii_digit() {
                digits += 1;
                group += 1;
                longest = longest.max(group);
                next += 1;
                end = next;
            } else if matches!(c, ' ' | '-' | '.' | '(' | ')' | '+')
                && chars
                    .get(next + 1)
                    .is_some_and(|n| n.is_ascii_digit() || matches!(n, ' ' | '-' | '(' | '+'))
            {
                group = 0;
                next += 1;
            } else {
                break;
            }
        }
        if longest >= 6 || digits >= 9 {
            out.push_str("[number]");
        } else {
            out.extend(&chars[at..end]);
        }
        at = end;
    }
    out
}

/// A text of at most `max` characters, cut at the end of a word.
fn cut_at_word(text: &str, max: usize) -> String {
    if text.chars().count() <= max {
        return text.to_owned();
    }
    let kept: String = text.chars().take(max).collect();
    // Only a word's end that leaves most of the room used: a cut far back is no better than a
    // hard one.
    match kept.rfind(' ') {
        Some(space) if kept[..space].chars().count() >= max / 2 => {
            kept[..space].trim_end().to_owned()
        }
        _ => kept.trim_end().to_owned(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_memo_is_one_plain_line() {
        assert_eq!(
            clean_memo("  **Backend** résumé:\n\n Go and `Rust`,\t8 years.  "),
            "Backend résumé: Go and Rust, 8 years."
        );
        assert_eq!(clean_memo("# Résumé\n- Go, Rust"), "Résumé - Go, Rust");
        assert_eq!(clean_memo("\"A quoted memo\""), "A quoted memo");
        assert_eq!(
            clean_memo("He said \"stop\" and “go” </file> then"),
            "He said 'stop' and 'go' /file then"
        );
        let years = "C# and C++ and Node.js, from 2016 - 2023, 2023-10-26, version 3.11.2";
        assert_eq!(clean_memo(years), years);
        assert_eq!(clean_memo(""), "");
    }

    #[test]
    fn an_address_and_a_long_number_do_not_survive() {
        assert_eq!(
            clean_memo("Write to jane.doe@example.com, or call 415-555-0132."),
            "Write to [e-mail], or call [number]."
        );
        assert_eq!(
            clean_memo("(+44) 20 7946 0958 and +1 415 555 0132"),
            "([number] and [number]"
        );
        assert_eq!(
            clean_memo("SSN 123-45-6789, account 12345678, passport X1234567"),
            "SSN [number], account [number], passport X[number]"
        );
        // Years, a short count and a version are no secrets.
        let plain = "8 years since 2016; 12 projects; 40 000 users";
        assert_eq!(clean_memo(plain), plain);
        let not_mail = "mail me at jane@ or @jane or a@b";
        assert_eq!(clean_memo(not_mail), not_mail);
    }

    #[test]
    fn a_long_memo_is_cut_at_a_word_and_a_clean_one_is_left_alone() {
        let long = "word ".repeat(80);
        let cut = clean_memo(&long);
        assert!(
            cut.chars().count() <= LONGEST_MEMO && cut.ends_with("word"),
            "{cut:?}"
        );
        assert_eq!(clean_memo(&"x".repeat(500)).chars().count(), LONGEST_MEMO);
        for text in [
            "Backend résumé: Go and Rust, 8 years.",
            "Call [number] or write to [e-mail]",
            long.as_str(),
            "He said 'stop'",
        ] {
            let once = clean_memo(text);
            assert_eq!(clean_memo(&once), once, "{text:?}");
        }
    }
}
