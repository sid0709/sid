//! Reads the tokens of Rust source: its strings, words and marks.

use super::*;

#[derive(Clone, Debug, PartialEq)]
pub(super) enum Token {
    Str(String),
    Id(String),
    Punct(char),
}

pub(super) struct Tok {
    pub(super) token: Token,
    pub(super) line: usize,
}

/// The tokens of Rust source: strings (with what they say), words and marks; comments and
/// spaces are left out.
pub(super) fn tokenize(source: &str) -> Vec<Tok> {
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
pub(super) fn unescape(raw: &str) -> String {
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

