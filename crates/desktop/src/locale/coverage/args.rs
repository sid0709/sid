//! The arguments of a call, and the texts written in them.

use super::*;

pub(super) fn arguments(tokens: &[Tok], open: usize) -> Vec<&[Tok]> {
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
pub(super) fn texts(arg: &[Tok]) -> Vec<(usize, String)> {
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
pub(super) fn formatted(arg: &[Tok]) -> Vec<(usize, String)> {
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
pub(super) fn all_texts(arg: &[Tok]) -> Vec<(usize, String)> {
    arg.iter()
        .filter_map(|tok| match &tok.token {
            Token::Str(text) => Some((tok.line, text.clone())),
            _ => None,
        })
        .collect()
}

/// The labels of a list of choices, `&[("value", "Label"), ..]`.
pub(super) fn labels(arg: &[Tok]) -> Vec<(usize, String)> {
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
