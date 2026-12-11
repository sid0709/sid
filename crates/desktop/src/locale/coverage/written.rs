//! Which texts a source file writes out for a person.

use super::*;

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
pub(super) fn written(source: &str, settings: bool) -> Vec<(usize, String)> {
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
