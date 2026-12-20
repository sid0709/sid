//! The arguments of a call, and the texts written in them.

use super::*;

/// The arguments of the call whose `(` is `tokens[open]`, each as its tokens.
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
