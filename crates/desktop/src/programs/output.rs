//! What a program prints, as much of it as is kept: its beginning and its end. A program that prints
//! without end would fill the app's memory otherwise, and one that is let to wait until somebody
//! reads would stand still.

use std::collections::VecDeque;

/// How many bytes of the beginning are kept, and as many of the end.
const PART: usize = 4 << 20;

#[derive(Default)]
pub(super) struct Output {
    beginning: Vec<u8>,
    end: VecDeque<u8>,
    left_out: u64,
}

impl Output {
    pub(super) fn hear(&mut self, bytes: &[u8]) {
        let (first, rest) = bytes.split_at(bytes.len().min(PART - self.beginning.len()));
        self.beginning.extend_from_slice(first);
        self.end.extend(rest);
        let over = self.end.len().saturating_sub(PART);
        self.end.drain(..over);
        self.left_out += over as u64;
    }

    /// The words of it. That a part is left out stands first, where whoever reads only the beginning
    /// sees it, and in the place of the part.
    pub(super) fn words(mut self) -> String {
        if self.left_out == 0 {
            self.beginning.extend(self.end);
            return String::from_utf8_lossy(&self.beginning).into_owned();
        }
        let whole = self.beginning.len() + self.end.len() + self.left_out as usize;
        let end = self.end.make_contiguous();
        // Neither part begins or ends within a letter.
        let within = end.iter().take(3).take_while(|byte| continues(**byte));
        let start = within.count();
        let beginning = whole_letters(&self.beginning);
        format!(
            "[This printed {whole} bytes, of which the first and the last {PART} are kept. Write long results to a file.]\n\
             {}\n[… {} bytes left out here …]\n{}",
            String::from_utf8_lossy(beginning),
            whole - beginning.len() - (end.len() - start),
            String::from_utf8_lossy(&end[start..])
        )
    }
}

/// Whether the byte goes on with a letter that began before it.
fn continues(byte: u8) -> bool {
    byte & 0xC0 == 0x80
}

/// The bytes without the beginning of a letter at their end.
fn whole_letters(bytes: &[u8]) -> &[u8] {
    let last = bytes.iter().rposition(|byte| !continues(*byte));
    let last = last.unwrap_or_default();
    match std::str::from_utf8(&bytes[last..]) {
        Err(error) if error.error_len().is_none() => &bytes[..last],
        _ => bytes,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn heard(chunks: &[&[u8]]) -> String {
        let mut output = Output::default();
        chunks.iter().for_each(|chunk| output.hear(chunk));
        output.words()
    }

    #[test]
    fn what_is_not_long_is_kept_as_it_came() {
        assert_eq!(heard(&[]), "");
        // A letter may come in two parts.
        let letters = "가나다\n".as_bytes();
        assert_eq!(heard(&[&letters[..4], &letters[4..]]), "가나다\n");
        assert_eq!(heard(&[b"a\xFFb"]), "a\u{FFFD}b");
        let full = vec![b'x'; 2 * PART];
        assert_eq!(heard(&[&full]).len(), 2 * PART, "as much as is kept");
    }

    #[test]
    fn of_more_the_beginning_and_the_end_are_kept_and_the_rest_is_counted() {
        let mut output = Output::default();
        let mut whole = 0;
        for number in 0..2_000_000 {
            let line = format!("줄 {number}\n");
            whole += line.len();
            output.hear(line.as_bytes());
            assert!(output.beginning.len() <= PART && output.end.len() <= PART);
        }
        let words = output.words();
        assert!(words.starts_with(&format!(
            "[This printed {whole} bytes, of which the first and the last 4194304 are kept. Write long results to a file.]\n줄 0\n줄 1\n"
        )));
        assert!(words.ends_with("\n줄 1999998\n줄 1999999\n"));
        assert!(!words.contains('\u{FFFD}'), "no letter is cut in two");
        let kept: usize = {
            let (before, after) = words.split_once("\n[… ").unwrap();
            let (left_out, after) = after.split_once(" bytes left out here …]\n").unwrap();
            let before = before.split_once('\n').unwrap().1;
            before.len() + after.len() + left_out.parse::<usize>().unwrap()
        };
        assert_eq!(kept, whole, "all of it is kept or counted");
        assert!(words.len() < 2 * PART + 300);
    }

    /// The first part ends one byte into a letter and the last begins one byte before the end of one: both bytes are left out.
    #[test]
    fn a_letter_cut_at_the_edge_of_a_part_is_left_out_and_counted() {
        let many = PART;
        let words = heard(&["가".repeat(many).as_bytes()]);
        let (before, after) = words.split_once("\n[… ").unwrap();
        let (left_out, after) = after.split_once(" bytes left out here …]\n").unwrap();
        let before = before.split_once('\n').unwrap().1;
        let letters = PART / 3;
        assert_eq!((before.len(), after.len()), (letters * 3, letters * 3));
        assert_eq!(left_out, (3 * many - 2 * letters * 3).to_string());
        assert!(before.chars().chain(after.chars()).all(|sign| sign == '가'));
        // Of plain letters nothing more is left out than has no room.
        let plain = heard(&[&vec![b'x'; 2 * PART + 5]]);
        assert!(plain.contains("\n[… 5 bytes left out here …]\n"));
    }

    #[test]
    fn a_part_ends_with_a_whole_letter() {
        for (bytes, kept) in [
            ("ab가".as_bytes(), 5),
            (&"ab가".as_bytes()[..4], 2),
            (&"ab가".as_bytes()[..3], 2),
            (&"a😀".as_bytes()[..4], 1),
            (&"가😀".as_bytes()[..4], 3),
            ("a😀".as_bytes(), 5),
            (b"abc", 3),
            // A byte that begins no letter is none that was cut.
            (b"ab\xFF", 3),
            (b"", 0),
        ] {
            assert_eq!(whole_letters(bytes).len(), kept, "{bytes:?}");
        }
    }
}
