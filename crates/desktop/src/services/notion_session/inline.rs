//! Inline Markdown, read into Notion's rich text: bold, italic, strikethrough, code spans,
//! `[text](address)` links, `<address>` links and bare addresses, which are links as well.

use serde_json::{Value, json};

const MAX_DEPTH: usize = 8;

#[derive(Clone, Default, PartialEq)]
struct Style {
    bold: bool,
    italic: bool,
    strike: bool,
    code: bool,
    link: Option<String>,
}

struct Segment {
    text: String,
    style: Style,
}

/// What stands at a position of the text.
enum Found<'a> {
    Code(String, usize),
    Link {
        label: &'a str,
        address: String,
        length: usize,
    },
    Address(String, usize),
    Break(usize),
    Emphasis {
        inner: &'a str,
        bold: bool,
        italic: bool,
        strike: bool,
        length: usize,
    },
}

/// Notion rich text for a piece of inline Markdown.
pub(super) fn to_rich(markdown: &str) -> Value {
    let mut segments = Vec::new();
    parse(markdown, &Style::default(), &mut segments, 0);
    let mut merged: Vec<Segment> = Vec::new();
    for segment in segments
        .into_iter()
        .filter(|segment| !segment.text.is_empty())
    {
        match merged.last_mut() {
            Some(last) if last.style == segment.style => last.text.push_str(&segment.text),
            _ => merged.push(segment),
        }
    }
    Value::Array(merged.iter().map(rich_segment).collect())
}

/// Rich text of one unformatted run.
pub(super) fn plain_rich(text: &str) -> Value {
    if text.is_empty() {
        json!([])
    } else {
        json!([[text]])
    }
}

fn rich_segment(segment: &Segment) -> Value {
    let style = &segment.style;
    let mut marks = Vec::new();
    for (on, name) in [
        (style.bold, "b"),
        (style.italic, "i"),
        (style.strike, "s"),
        (style.code, "c"),
    ] {
        if on {
            marks.push(json!([name]));
        }
    }
    if let Some(address) = &style.link {
        marks.push(json!(["a", address]));
    }
    if marks.is_empty() {
        json!([segment.text])
    } else {
        json!([segment.text, marks])
    }
}

fn parse(source: &str, style: &Style, out: &mut Vec<Segment>, depth: usize) {
    let bytes = source.as_bytes();
    let mut buffer = String::new();
    let mut at = 0;
    let flush = |buffer: &mut String, out: &mut Vec<Segment>| {
        if !buffer.is_empty() {
            out.push(Segment {
                text: std::mem::take(buffer),
                style: style.clone(),
            });
        }
    };
    while at < bytes.len() {
        if bytes[at] == b'\\' && bytes.get(at + 1).is_some_and(u8::is_ascii_punctuation) {
            buffer.push(char::from(bytes[at + 1]));
            at += 2;
            continue;
        }
        let found = if depth < MAX_DEPTH {
            recognize(source, at, style)
        } else {
            None
        };
        match found {
            Some(Found::Code(text, length)) => {
                flush(&mut buffer, out);
                out.push(Segment {
                    text,
                    style: Style {
                        code: true,
                        ..style.clone()
                    },
                });
                at += length;
            }
            Some(Found::Link {
                label,
                address,
                length,
            }) => {
                flush(&mut buffer, out);
                let linked = Style {
                    link: Some(address.clone()),
                    ..style.clone()
                };
                let before = out.len();
                parse(label, &linked, out, depth + 1);
                if out.len() == before {
                    out.push(Segment {
                        text: address,
                        style: linked,
                    });
                }
                at += length;
            }
            Some(Found::Address(address, length)) => {
                flush(&mut buffer, out);
                let linked = Style {
                    link: Some(address.clone()),
                    ..style.clone()
                };
                out.push(Segment {
                    text: address,
                    style: linked,
                });
                at += length;
            }
            Some(Found::Break(length)) => {
                buffer.push('\n');
                at += length;
            }
            Some(Found::Emphasis {
                inner,
                bold,
                italic,
                strike,
                length,
            }) => {
                flush(&mut buffer, out);
                let inside = Style {
                    bold: style.bold || bold,
                    italic: style.italic || italic,
                    strike: style.strike || strike,
                    ..style.clone()
                };
                parse(inner, &inside, out, depth + 1);
                at += length;
            }
            None if matches!(bytes[at], b'*' | b'_' | b'~' | b'`') => {
                // A run of markers that closes nothing is text, all of it: read one marker at a
                // time, the rest of the run would find a shorter pair inside it, and a long run
                // would be looked at again from each of its marks.
                let run = bytes[at..]
                    .iter()
                    .take_while(|byte| **byte == bytes[at])
                    .count();
                buffer.push_str(&source[at..at + run]);
                at += run;
            }
            None => {
                let Some(character) = source[at..].chars().next() else {
                    break;
                };
                buffer.push(character);
                at += character.len_utf8();
            }
        }
    }
    flush(&mut buffer, out);
}

/// How far a mark looks for what closes it, and how far a link looks for its label and its
/// address. What is longer is text: this keeps a long line of brackets or asterisks from costing
/// time that grows with the square of its length.
const SCAN: usize = 2048;
const LABEL: usize = 1024;
const ADDRESS: usize = 2048;

fn window(text: &str, limit: usize) -> &str {
    let mut end = limit.min(text.len());
    while !text.is_char_boundary(end) {
        end -= 1;
    }
    &text[..end]
}

fn recognize<'a>(source: &'a str, at: usize, style: &Style) -> Option<Found<'a>> {
    let rest = window(&source[at..], SCAN);
    let before = source[..at].chars().next_back();
    match rest.as_bytes()[0] {
        b'`' => code_span(rest).map(|(text, length)| Found::Code(text, length)),
        b'[' => link(window(&source[at..], LABEL + ADDRESS + 8)),
        b'<' => auto_link(rest).or_else(|| line_break(rest)),
        b'*' | b'_' | b'~' => emphasis(rest, before),
        b'h' if style.link.is_none() && before.is_none_or(|c| !c.is_alphanumeric()) => {
            bare_address(rest)
        }
        _ => None,
    }
}

/// A run of backticks, what follows, and the run of the same length that closes it.
fn code_span(rest: &str) -> Option<(String, usize)> {
    let bytes = rest.as_bytes();
    let opening = bytes.iter().take_while(|byte| **byte == b'`').count();
    let mut at = opening;
    while at < bytes.len() {
        if bytes[at] != b'`' {
            at += 1;
            continue;
        }
        let run = bytes[at..].iter().take_while(|byte| **byte == b'`').count();
        if run == opening {
            let raw = &rest[opening..at];
            let padded = raw.len() > 1
                && raw.starts_with(' ')
                && raw.ends_with(' ')
                && !raw.trim().is_empty();
            let text = if padded { &raw[1..raw.len() - 1] } else { raw };
            return (!text.is_empty()).then(|| (text.to_owned(), at + opening));
        }
        at += run;
    }
    None
}

/// The index of the bracket that closes the one at `from`, counting nested pairs, looking no
/// further than `limit` bytes.
fn matching(text: &str, from: usize, open: u8, close: u8, limit: usize) -> Option<usize> {
    let bytes = text.as_bytes();
    let end = bytes.len().min(from.saturating_add(limit));
    let (mut depth, mut at) = (0usize, from);
    while at < end {
        let byte = bytes[at];
        if byte == b'\\' {
            at += 1 + text[at + 1..].chars().next().map_or(0, char::len_utf8);
            continue;
        }
        if byte == open {
            depth += 1;
        } else if byte == close {
            depth = depth.checked_sub(1)?;
            if depth == 0 {
                return Some(at);
            }
        }
        at += 1;
    }
    None
}

/// An address Notion will take as a link.
fn linkable(address: &str) -> Option<String> {
    ["https://", "http://", "mailto:"]
        .iter()
        .any(|scheme| address.starts_with(scheme) && address.len() > scheme.len())
        .then(|| address.to_owned())
}

fn link(rest: &str) -> Option<Found<'_>> {
    let close = matching(rest, 0, b'[', b']', LABEL)?;
    if rest.as_bytes().get(close + 1) != Some(&b'(') {
        return None;
    }
    let end = matching(rest, close + 1, b'(', b')', ADDRESS)?;
    let target = rest[close + 2..end].split_whitespace().next()?;
    let address = linkable(target.trim_matches(['<', '>']))?;
    Some(Found::Link {
        label: &rest[1..close],
        address,
        length: end + 1,
    })
}

fn auto_link(rest: &str) -> Option<Found<'_>> {
    let end = rest.find('>')?;
    let address = &rest[1..end];
    if address.contains(char::is_whitespace) {
        return None;
    }
    Some(Found::Address(linkable(address)?, end + 1))
}

fn line_break(rest: &str) -> Option<Found<'_>> {
    ["<br>", "<br/>", "<br />"]
        .iter()
        .find(|tag| {
            rest.get(..tag.len())
                .is_some_and(|head| head.eq_ignore_ascii_case(tag))
        })
        .map(|tag| Found::Break(tag.len()))
}

/// `https://…` written out in the text, without its trailing punctuation.
fn bare_address(rest: &str) -> Option<Found<'_>> {
    let scheme = ["https://", "http://"]
        .into_iter()
        .find(|scheme| rest.starts_with(scheme))?;
    let end = rest
        .find(|c: char| c.is_whitespace() || c == '<' || c == '>')
        .unwrap_or(rest.len());
    let mut address = &rest[..end];
    while let Some(last) = address.chars().next_back() {
        let unbalanced = |open: char, close: char| {
            last == close && address.matches(open).count() < address.matches(close).count()
        };
        if ".,;:!?'\"*_~".contains(last) || unbalanced('(', ')') || unbalanced('[', ']') {
            address = &address[..address.len() - last.len_utf8()];
        } else {
            break;
        }
    }
    (address.len() > scheme.len()).then(|| Found::Address(address.to_owned(), address.len()))
}

fn emphasis<'a>(rest: &'a str, before: Option<char>) -> Option<Found<'a>> {
    let bytes = rest.as_bytes();
    let marker = bytes[0];
    let run = bytes.iter().take_while(|byte| **byte == marker).count();
    let count = match marker {
        b'~' if run >= 2 => 2,
        b'~' => return None,
        _ => run.min(3),
    };
    let after = rest[count..].chars().next()?;
    if after.is_whitespace() || (marker == b'_' && before.is_some_and(char::is_alphanumeric)) {
        return None;
    }
    let close = find_close(rest, count, marker, count)?;
    let inner = &rest[count..close];
    if inner.trim().is_empty() {
        return None;
    }
    let (bold, italic, strike) = match (marker, count) {
        (b'~', _) => (false, false, true),
        (_, 1) => (false, true, false),
        (_, 2) => (true, false, false),
        _ => (true, true, false),
    };
    Some(Found::Emphasis {
        inner,
        bold,
        italic,
        strike,
        length: close + count,
    })
}

/// The index of the run of `count` markers that closes an emphasis opened before `from`.
fn find_close(rest: &str, from: usize, marker: u8, count: usize) -> Option<usize> {
    let bytes = rest.as_bytes();
    let mut at = from;
    while at < bytes.len() {
        let byte = bytes[at];
        if byte == b'\\' {
            at += 1 + rest[at + 1..].chars().next().map_or(0, char::len_utf8);
        } else if byte == b'`' {
            let skipped = code_span(&rest[at..]).map_or_else(
                || bytes[at..].iter().take_while(|b| **b == b'`').count(),
                |(_, length)| length,
            );
            at += skipped;
        } else if byte == marker {
            let run = bytes[at..].iter().take_while(|b| **b == marker).count();
            if run == count && at > from {
                let previous = rest[..at].chars().next_back();
                let next = rest[at + count..].chars().next();
                let closes = previous.is_some_and(|c| !c.is_whitespace())
                    && (marker != b'_' || next.is_none_or(|c| !c.is_alphanumeric()));
                if closes {
                    return Some(at);
                }
            }
            at += run;
        } else {
            at += 1;
        }
    }
    None
}
