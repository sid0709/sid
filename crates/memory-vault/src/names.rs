//! The paths, ids and memo lines the vault allows. What reads the vault for a run holds the same
//! rules (`agent.rs`).

use std::collections::HashSet;

use ring::rand::{SecureRandom, SystemRandom};
use unicode_segmentation::UnicodeSegmentation;

use crate::text::{fold, key};

/// The longest path, in bytes of UTF-8.
pub const LONGEST_PATH: usize = 1024;
/// The longest memo, in characters.
pub const LONGEST_MEMO: usize = 200;

/// Relative, `/` between the parts, no empty part, no `.` or `..`, no control character (a newline
/// would break a line of the standing instruction in two).
pub fn is_valid_path(path: &str) -> bool {
    !path.is_empty()
        && path.len() <= LONGEST_PATH
        && !path.starts_with('/')
        && !path.chars().any(char::is_control)
        && path.split('/').all(|part| {
            let part = part.trim();
            !part.is_empty() && part != "." && part != ".."
        })
}

/// What the person typed as a name, made into a path: control characters become spaces, empty
/// parts and `.` and `..` go, each part is trimmed. Nothing when nothing is left.
pub fn clean_path(raw: &str) -> Option<String> {
    let text: String = raw
        .chars()
        .map(|c| if c.is_control() { ' ' } else { c })
        .collect();
    let path = text
        .split('/')
        .map(str::trim)
        .filter(|part| !part.is_empty() && *part != "." && *part != "..")
        .collect::<Vec<_>>()
        .join("/");
    (!path.is_empty() && path.len() <= LONGEST_PATH).then_some(path)
}

pub fn parts(path: &str) -> Vec<&str> {
    path.split('/').filter(|part| !part.is_empty()).collect()
}

/// The last part: the file's name.
pub fn name_of(path: &str) -> &str {
    parts(path).last().copied().unwrap_or(path)
}

/// Everything before the last part, or nothing at the top.
pub fn folder_of(path: &str) -> String {
    let mut parts = parts(path);
    parts.pop();
    parts.join("/")
}

/// The name without its extension, and the extension with its dot (`.pdf`) or nothing.
pub fn split_name(name: &str) -> (&str, &str) {
    match name.rfind('.') {
        None | Some(0) => (name, ""),
        Some(dot) => {
            let ext = &name[dot..];
            let length = ext.chars().count();
            if !(2..=9).contains(&length) || ext.contains(' ') {
                (name, "")
            } else {
                (&name[..dot], ext)
            }
        }
    }
}

/// The path, or the path with a number before its extension when `taken` (path keys) has it
/// already: two names that differ only by case are one name on the person's disk.
pub fn unique_path(path: &str, taken: &HashSet<String>) -> String {
    if !taken.contains(&key(path)) {
        return path.to_owned();
    }
    let folder = folder_of(path);
    let (stem, ext) = split_name(name_of(path));
    (2..)
        .map(|n| {
            if folder.is_empty() {
                format!("{stem} {n}{ext}")
            } else {
                format!("{folder}/{stem} {n}{ext}")
            }
        })
        .find(|candidate| !taken.contains(&key(candidate)))
        .expect("there is always a number not taken yet")
}

/// Whether `path` is inside the folder named by `folder` (a folder's path key).
pub fn is_inside(path: &str, folder: &str) -> bool {
    key(path)
        .strip_prefix(folder)
        .is_some_and(|rest| rest.starts_with('/'))
}

/// The text as lowercase ASCII letters and digits, any run of anything else as one `separator`.
pub fn slug(text: &str, separator: char, fallback: &str, limit: usize) -> String {
    let mut out = String::new();
    let mut gap = false;
    for c in fold(text).chars() {
        if c.is_ascii_lowercase() || c.is_ascii_digit() {
            if gap && !out.is_empty() {
                out.push(separator);
            }
            gap = false;
            out.push(c);
        } else {
            gap = true;
        }
    }
    out.truncate(limit);
    while out.ends_with(separator) {
        out.pop();
    }
    if out.is_empty() {
        fallback.to_owned()
    } else {
        out
    }
}

/// `base`, or `base` with a number after it when `taken` has it already.
pub fn unique_name(base: &str, taken: &HashSet<String>, separator: &str) -> String {
    if !taken.contains(base) {
        return base.to_owned();
    }
    (2..)
        .map(|n| format!("{base}{separator}{n}"))
        .find(|candidate| !taken.contains(candidate))
        .expect("there is always a number not taken yet")
}

/// Whether `id` can be an entry's id.
pub fn is_valid_id(id: &str) -> bool {
    !id.is_empty()
        && id.len() <= 64
        && id
            .bytes()
            .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'_' || b == b'-')
}

/// A private note's id is also the key the model names it by: letters, digits and underscores.
pub fn is_valid_key(id: &str) -> bool {
    is_valid_id(id) && !id.contains('-')
}

/// A random id: a letter that says what it is, then hex digits.
pub fn random_id(prefix: &str, digits: usize) -> String {
    let mut bytes = vec![0u8; digits];
    if SystemRandom::new().fill(&mut bytes).is_err() {
        // The system's randomness is never expected to fail; the time still keeps ids apart.
        let now = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map(|since| since.as_nanos())
            .unwrap_or_default();
        for (index, byte) in bytes.iter_mut().enumerate() {
            *byte = (now >> (index % 16 * 4)) as u8;
        }
    }
    let mut out = prefix.to_owned();
    out.extend(
        bytes
            .iter()
            .filter_map(|byte| char::from_digit(u32::from(byte % 16), 16)),
    );
    out
}

/// A memo as it is typed: one line, cut at the limit, and nothing else touched, so that a space
/// typed last stays where it is.
pub fn typed_memo(text: &str) -> String {
    text.graphemes(true)
        .map(|grapheme| match grapheme {
            "\n" | "\r\n" | "\r" | "\t" => " ",
            other => other,
        })
        .take(LONGEST_MEMO)
        .collect()
}

/// A memo as it is written to the file: the spaces collapsed, none at either end.
pub fn normalized_memo(text: &str) -> String {
    typed_memo(text)
        .split(' ')
        .filter(|word| !word.is_empty())
        .collect::<Vec<_>>()
        .join(" ")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn paths_are_checked_and_cleaned() {
        for good in [
            "a",
            "A/b c.pdf",
            "Resume - Stanley/Go + Rust/Stanley Wang.pdf",
            "C#/50% off?",
        ] {
            assert!(is_valid_path(good), "{good}");
        }
        for bad in ["", "/a", "a//b", "a/./b", "a/../b", "a/ /b", "a\nb", "a/"] {
            assert!(!is_valid_path(bad), "{bad:?}");
        }
        assert!(!is_valid_path(&"x".repeat(1025)));
        assert_eq!(
            clean_path("  Answers / Why\tremote /./.. /"),
            Some("Answers/Why remote".into())
        );
        assert_eq!(clean_path(" / . "), None);
    }

    #[test]
    fn names_are_split_and_made_unique_whatever_their_case() {
        assert_eq!(split_name("Jane Doe.pdf"), ("Jane Doe", ".pdf"));
        assert_eq!(split_name(".env"), (".env", ""));
        assert_eq!(split_name("v1.2 final"), ("v1.2 final", ""));
        assert_eq!(split_name("a.verylongext"), ("a.verylongext", ""));
        let taken: HashSet<String> = ["Resume/Jane.pdf", "resume/jane 2.pdf", "Note"]
            .iter()
            .map(|p| key(p))
            .collect();
        assert_eq!(unique_path("resume/JANE.pdf", &taken), "resume/JANE 3.pdf");
        assert_eq!(unique_path("note", &taken), "note 2");
        assert!(is_inside("Resume/Go/a.pdf", &key("resume/go")));
        assert!(!is_inside("Resume/Gopher/a.pdf", &key("resume/go")));
    }

    #[test]
    fn ids_are_made_of_plain_letters() {
        assert_eq!(slug("National ID", '_', "private", 48), "national_id");
        assert_eq!(
            slug("Émigré's — número 2", '_', "x", 48),
            "emigre_s_numero_2"
        );
        assert_eq!(slug("한글", '_', "private", 48), "private");
        assert_eq!(slug(&"a ".repeat(40), '_', "x", 48).len(), 47);
        let taken: HashSet<String> = ["key".to_string(), "key_2".to_string()].into();
        assert_eq!(unique_name("key", &taken, "_"), "key_3");
        let id = random_id("f", 6);
        assert!(
            id.len() == 7 && id.starts_with('f') && is_valid_key(&id),
            "{id}"
        );
    }

    #[test]
    fn a_memo_is_one_line_of_at_most_two_hundred_characters() {
        assert_eq!(typed_memo("a\nb\tc\r\nd "), "a b c d ");
        assert_eq!(normalized_memo("  a \n  b  "), "a b");
        assert_eq!(typed_memo(&"é".repeat(300)).chars().count(), 200);
        assert_eq!(typed_memo(&"👩‍👩‍👧".repeat(300)).graphemes(true).count(), 200);
    }
}
