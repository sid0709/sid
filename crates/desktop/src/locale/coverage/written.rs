//! Which texts a source file writes out for a person.

use super::*;

/// The texts a source file writes out, with the line of each.
pub(super) fn written(source: &str) -> Vec<(usize, String)> {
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
            "status" if method => {
                found.extend(args().first().map(|arg| texts(arg)).unwrap_or_default());
            }
            _ => {}
        }
    }
    found
}
