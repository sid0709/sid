//! Reads Sid's source for the English texts it writes out for a person, and says which have no
//! Korean: the texts given to `t`, `phrase`, `join` and `Text::Words`, those given as titles,
//! details, labels and placeholders to the parts of the Settings pages (`row`, `switch`, ...), and
//! the messages of the status line of Settings. A text Sid writes some other way (a table, a
//! constant, a text chosen at run time) is not seen here; the drawing tests of the pages see
//! those that are shown in the pages they draw.

use std::{
    fs,
    path::{Path, PathBuf},
};

use super::ko;

#[derive(Clone, Debug, PartialEq)]
enum Token {
    Str(String),
    Id(String),
    Punct(char),
}

struct Tok {
    token: Token,
    line: usize,
}

/// The tokens of Rust source: strings (with what they say), words and marks; comments and
/// spaces are left out.
fn tokenize(source: &str) -> Vec<Tok> {
    let chars: Vec<char> = source.chars().collect();
    let mut tokens = Vec::new();
    let (mut at, mut line) = (0, 1);
    let is_word = |c: char| c.is_alphanumeric() || c == '_';
    while at < chars.len() {
        let c = chars[at];
        if c == '\n' {
            line += 1;
            at += 1;
        } else if c.is_whitespace() {
            at += 1;
        } else if c == '/' && chars.get(at + 1) == Some(&'/') {
            while at < chars.len() && chars[at] != '\n' {
                at += 1;
            }
        } else if c == '/' && chars.get(at + 1) == Some(&'*') {
            let mut depth = 0;
            while at < chars.len() {
                if chars[at] == '/' && chars.get(at + 1) == Some(&'*') {
                    depth += 1;
                    at += 2;
                } else if chars[at] == '*' && chars.get(at + 1) == Some(&'/') {
                    depth -= 1;
                    at += 2;
                    if depth == 0 {
                        break;
                    }
                } else {
                    line += usize::from(chars[at] == '\n');
                    at += 1;
                }
            }
        } else if (c == 'r' || (c == 'b' && chars.get(at + 1) == Some(&'r')))
            && at
                .checked_sub(1)
                .is_none_or(|before| !is_word(chars[before]))
            && {
                let mut look = at + usize::from(c == 'b') + 1;
                while chars.get(look) == Some(&'#') {
                    look += 1;
                }
                chars.get(look) == Some(&'"')
            }
        {
            // A raw string: r"..", r#".."#.
            let mut open = at + usize::from(c == 'b') + 1;
            let mut hashes = 0;
            while chars[open] == '#' {
                hashes += 1;
                open += 1;
            }
            let start = open + 1;
            let mut end = start;
            while !(chars[end] == '"' && (1..=hashes).all(|n| chars.get(end + n) == Some(&'#'))) {
                end += 1;
            }
            let text: String = chars[start..end].iter().collect();
            tokens.push(Tok {
                token: Token::Str(text.clone()),
                line,
            });
            line += text.matches('\n').count();
            at = end + 1 + hashes;
        } else if c == '"' || (c == 'b' && chars.get(at + 1) == Some(&'"')) {
            at += usize::from(c == 'b') + 1;
            let first = line;
            let mut raw = String::new();
            while chars[at] != '"' {
                if chars[at] == '\\' {
                    raw.push('\\');
                    at += 1;
                }
                line += usize::from(chars[at] == '\n');
                raw.push(chars[at]);
                at += 1;
            }
            at += 1;
            tokens.push(Tok {
                token: Token::Str(unescape(&raw)),
                line: first,
            });
        } else if c == '\'' {
            // A character, or the mark of a lifetime.
            let rest = &chars[at + 1..];
            let closes = if rest.first() == Some(&'\\') {
                rest.iter().skip(2).position(|&c| c == '\'').map(|n| n + 3)
            } else {
                (rest.get(1) == Some(&'\'')).then_some(2)
            };
            at += 1 + closes.unwrap_or(0);
            if closes.is_none() {
                while chars.get(at).is_some_and(|&c| is_word(c)) {
                    at += 1;
                }
            }
        } else if is_word(c) {
            let start = at;
            while chars.get(at).is_some_and(|&c| is_word(c)) {
                at += 1;
            }
            tokens.push(Tok {
                token: Token::Id(chars[start..at].iter().collect()),
                line,
            });
        } else {
            tokens.push(Tok {
                token: Token::Punct(c),
                line,
            });
            at += 1;
        }
    }
    tokens
}

/// What a string literal says, from what is written between its quotes.
fn unescape(raw: &str) -> String {
    let chars: Vec<char> = raw.chars().collect();
    let mut out = String::new();
    let mut at = 0;
    while at < chars.len() {
        if chars[at] != '\\' {
            out.push(chars[at]);
            at += 1;
            continue;
        }
        at += 1;
        match chars[at] {
            'n' => out.push('\n'),
            'r' => out.push('\r'),
            't' => out.push('\t'),
            '0' => out.push('\0'),
            'u' => {
                let close = chars[at..].iter().position(|&c| c == '}').unwrap() + at;
                let code: String = chars[at + 2..close].iter().filter(|&&c| c != '_').collect();
                out.push(char::from_u32(u32::from_str_radix(&code, 16).unwrap()).unwrap());
                at = close;
            }
            'x' => {
                let code: String = chars[at + 1..at + 3].iter().collect();
                out.push(char::from(u8::from_str_radix(&code, 16).unwrap()));
                at += 2;
            }
            '\n' => {
                while chars.get(at + 1).is_some_and(|c| c.is_whitespace()) {
                    at += 1;
                }
            }
            other => out.push(other),
        }
        at += 1;
    }
    out
}

/// The arguments of the call whose `(` is `tokens[open]`, each as its tokens.
fn arguments(tokens: &[Tok], open: usize) -> Vec<&[Tok]> {
    let mut args = Vec::new();
    let (mut depth, mut start) = (0, open + 1);
    for (at, tok) in tokens.iter().enumerate().skip(open) {
        match tok.token {
            Token::Punct('(' | '[' | '{') => depth += 1,
            Token::Punct(')' | ']' | '}') => {
                depth -= 1;
                if depth == 0 {
                    if at > start {
                        args.push(&tokens[start..at]);
                    }
                    return args;
                }
            }
            Token::Punct(',') if depth == 1 => {
                args.push(&tokens[start..at]);
                start = at + 1;
            }
            _ => {}
        }
    }
    args
}

/// The strings an argument is made of, outside any call or array inside it: `"a"`, `&"a"`,
/// `if x { "a" } else { "b" }`.
fn texts(arg: &[Tok]) -> Vec<(usize, String)> {
    let mut depth = 0;
    // Whether each `(` or `[` open now is one that counts: the `(` of `Some(` does not.
    let mut open = Vec::new();
    let mut found = Vec::new();
    for (at, tok) in arg.iter().enumerate() {
        match &tok.token {
            Token::Punct(mark @ ('(' | '[')) => {
                let some = *mark == '('
                    && at > 0
                    && matches!(&arg[at - 1].token, Token::Id(word) if word == "Some");
                open.push(!some);
                depth += i32::from(!some);
            }
            Token::Punct(')' | ']') => depth -= i32::from(open.pop().unwrap_or(true)),
            Token::Str(text) if depth == 0 => found.push((tok.line, text.clone())),
            _ => {}
        }
    }
    found
}

/// The sentences made with `format!` in an argument: Sid's words with parts in them, which
/// `phrase` tells in Korean and `format!` does not.
fn formatted(arg: &[Tok]) -> Vec<(usize, String)> {
    let mut found = Vec::new();
    for (at, tok) in arg.iter().enumerate() {
        let made = matches!(&tok.token, Token::Id(word) if word == "format")
            && matches!(
                arg.get(at + 1).map(|next| &next.token),
                Some(Token::Punct('!'))
            )
            && matches!(
                arg.get(at + 2).map(|next| &next.token),
                Some(Token::Punct('('))
            );
        if !made {
            continue;
        }
        if let Some(Token::Str(text)) = arg.get(at + 3).map(|next| &next.token) {
            // What is left of it without its parts: words that are Sid's.
            let mut words = String::new();
            let mut inside = false;
            for letter in text.chars() {
                match letter {
                    '{' => inside = true,
                    '}' => inside = false,
                    _ if !inside => words.push(letter),
                    _ => {}
                }
            }
            let has_words = words
                .split(|letter: char| !letter.is_ascii_alphabetic())
                .any(|word| word.len() >= 3);
            if has_words {
                found.push((tok.line, text.clone()));
            }
        }
    }
    found
}

/// Every string in an argument, however deep: for `join(&["a", "b"])`.
fn all_texts(arg: &[Tok]) -> Vec<(usize, String)> {
    arg.iter()
        .filter_map(|tok| match &tok.token {
            Token::Str(text) => Some((tok.line, text.clone())),
            _ => None,
        })
        .collect()
}

/// The labels of a list of choices, `&[("value", "Label"), ..]`.
fn labels(arg: &[Tok]) -> Vec<(usize, String)> {
    let mut found = Vec::new();
    let (mut depth, mut member) = (0, 0);
    for (at, tok) in arg.iter().enumerate() {
        match &tok.token {
            Token::Punct('(' | '[') => {
                depth += 1;
                member = 0;
            }
            Token::Punct(')' | ']') => depth -= 1,
            Token::Punct(',') if depth == 2 => member += 1,
            Token::Str(text) if depth == 2 && member == 1 => {
                let alone = !matches!(
                    arg.get(at + 1).map(|next| &next.token),
                    Some(Token::Punct('.'))
                );
                if alone {
                    found.push((tok.line, text.clone()));
                }
            }
            _ => {}
        }
    }
    found
}

/// The parts of a Settings page and where their texts are: the arguments that are titles,
/// details, labels and placeholders, and the argument that is a list of choices.
const PARTS: &[(&str, &[usize], Option<usize>)] = &[
    ("group", &[0, 1], None),
    ("description", &[0, 1], None),
    ("row", &[0, 1], None),
    ("row_link", &[0, 1], None),
    ("switch", &[2], None),
    ("submit", &[3], None),
    ("option", &[1], None),
    ("segment", &[2], Some(3)),
    ("form", &[3], None),
    ("input", &[1, 3], None),
    ("select", &[1], Some(2)),
    ("confirm", &[3, 4], None),
    ("popup", &[2], Some(3)),
    ("sheet", &[0, 1, 2], None),
    ("icon_submit", &[3], None),
    // The functions of the pages that pass their texts on to those.
    ("button", &[1], None),
    ("disclosure", &[0], None),
    ("guest", &[0], None),
    ("example", &[0], None),
    ("prompt", &[1], None),
    ("item", &[0, 1], None),
    ("check", &[1, 2], None),
    ("choice", &[0, 1], Some(4)),
    ("model_row", &[1, 2, 4, 5], None),
    ("text_row", &[1, 2], None),
    ("autofill_group", &[2, 3], None),
    ("transfer_form", &[1, 2, 3], None),
    ("secret", &[1], None),
    ("password", &[1], None),
    ("optional_secret", &[1], None),
    ("editor", &[3], None),
    ("field", &[1, 3, 4], None),
    ("device", &[0], None),
];

/// The texts a source file writes out, with the line of each. `settings` is whether it is one of
/// the files of the Settings pages, which call their parts by name.
fn written(source: &str, settings: bool) -> Vec<(usize, String)> {
    let tokens = tokenize(source);
    // What follows `#[cfg(test)]` is test code.
    let end = tokens
        .windows(7)
        .position(|window| {
            let marks = ['#', '[', 'c', '(', 't', ')', ']'];
            window
                .iter()
                .zip(marks)
                .all(|(tok, mark)| match &tok.token {
                    Token::Punct(found) => *found == mark,
                    Token::Id(word) => match mark {
                        'c' => word == "cfg",
                        't' => word == "test",
                        _ => false,
                    },
                    Token::Str(_) => false,
                })
        })
        .unwrap_or(tokens.len());
    let tokens = &tokens[..end];
    let mut found = Vec::new();
    for (at, tok) in tokens.iter().enumerate() {
        let Token::Id(name) = &tok.token else {
            continue;
        };
        if tokens.get(at + 1).map(|next| &next.token) != Some(&Token::Punct('(')) {
            continue;
        }
        let before = at.checked_sub(1).map(|before| &tokens[before].token);
        if matches!(before, Some(Token::Id(word)) if word == "fn") {
            continue;
        }
        let method = before == Some(&Token::Punct('.'));
        let args = || arguments(tokens, at + 1);
        match name.as_str() {
            "t" | "phrase" if !method => {
                found.extend(args().first().map(|arg| texts(arg)).unwrap_or_default());
            }
            "Words" if before == Some(&Token::Punct(':')) => {
                found.extend(args().first().map(|arg| texts(arg)).unwrap_or_default());
            }
            "join" if !method => {
                found.extend(args().first().map(|arg| all_texts(arg)).unwrap_or_default());
            }
            "status" if method => {
                found.extend(args().first().map(|arg| texts(arg)).unwrap_or_default());
            }
            part if settings && !method => {
                let Some((_, positions, choices)) = PARTS.iter().find(|(known, ..)| *known == part)
                else {
                    continue;
                };
                let args = args();
                for position in *positions {
                    for (line, text) in args
                        .get(*position)
                        .map(|arg| formatted(arg))
                        .unwrap_or_default()
                    {
                        found.push((line, format!("format!({text:?}): tell it with phrase")));
                    }
                    for (line, text) in args
                        .get(*position)
                        .map(|arg| texts(arg))
                        .unwrap_or_default()
                    {
                        // The notes of a form are told line by line.
                        if part == "transfer_form" && *position == 2 {
                            found.extend(text.lines().map(|note| (line, note.to_owned())));
                        } else {
                            found.push((line, text));
                        }
                    }
                }
                if let Some(position) = choices {
                    found.extend(
                        args.get(*position)
                            .map(|arg| labels(arg))
                            .unwrap_or_default(),
                    );
                }
            }
            _ => {}
        }
    }
    found
}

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
