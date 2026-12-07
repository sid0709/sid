//! Notion's rich text, `[[text, [[mark, argument?], …]], …]`, read as Markdown or as plain text.

use serde_json::Value;

use super::{
    args::{compact, page_url},
    records::Records,
};

/// What a rendering saw, for the readback a write is checked against.
#[derive(Default)]
pub(super) struct Stats {
    pub blocks: usize,
    pub tables: usize,
    /// Links inside rich text. Mentions, bookmarks and child pages are not counted.
    pub links: usize,
}

struct Segment<'a> {
    text: &'a str,
    marks: &'a [Value],
}

fn segments(rich: &Value) -> impl Iterator<Item = Segment<'_>> {
    rich.as_array().into_iter().flatten().filter_map(|segment| {
        let parts = segment.as_array()?;
        Some(Segment {
            text: parts.first()?.as_str()?,
            marks: parts
                .get(1)
                .and_then(Value::as_array)
                .map_or(&[][..], Vec::as_slice),
        })
    })
}

fn mark_name(mark: &Value) -> Option<&str> {
    mark.as_array()?.first()?.as_str()
}

fn has_mark(marks: &[Value], name: &str) -> bool {
    marks.iter().any(|mark| mark_name(mark) == Some(name))
}

/// The argument of a mark that has one: the address of `["a", address]`.
fn mark_argument<'a>(marks: &'a [Value], name: &str) -> Option<&'a Value> {
    marks
        .iter()
        .find(|mark| mark_name(mark) == Some(name))?
        .as_array()?
        .get(1)
}

/// How many links a piece of rich text holds.
pub(super) fn count_links(rich: &Value) -> usize {
    segments(rich)
        .filter(|segment| mark_argument(segment.marks, "a").is_some())
        .count()
}

/// The words of rich text with no marks and no mentions resolved. Safe where a title may
/// mention itself.
pub(super) fn flat(rich: &Value) -> String {
    segments(rich)
        .filter(|segment| segment.text != "‣")
        .map(|segment| segment.text)
        .collect()
}

/// The words of rich text, mentions and dates written out, with no Markdown.
pub(super) fn to_plain(rich: &Value, records: &Records) -> String {
    segments(rich)
        .map(|segment| mention(&segment, records, false).unwrap_or_else(|| segment.text.to_owned()))
        .collect()
}

/// Rich text as inline Markdown: bold, italic, strikethrough, code and links kept.
pub(super) fn to_markdown(rich: &Value, records: &Records, stats: &mut Stats) -> String {
    let mut out = String::new();
    for segment in segments(rich) {
        if let Some(text) = mention(&segment, records, true) {
            out.push_str(&text);
            continue;
        }
        let mut text = segment.text.to_owned();
        if has_mark(segment.marks, "c") {
            text = code_span(&text);
        }
        for (name, marker) in [("s", "~~"), ("i", "*"), ("b", "**")] {
            if has_mark(segment.marks, name) {
                text = wrap(&text, marker);
            }
        }
        if let Some(address) = mark_argument(segment.marks, "a").and_then(Value::as_str) {
            stats.links += 1;
            text = link(&text, address);
        }
        out.push_str(&text);
    }
    out
}

/// A block's title, as plain text.
pub(super) fn title_of(block: &Value, records: &Records) -> String {
    to_plain(&block["properties"]["title"], records)
}

/// A block's title, or the name of the database it holds when it has no title of its own.
pub(super) fn display_title(block: &Value, records: &Records) -> String {
    let title = title_of(block, records);
    if !title.trim().is_empty() {
        return title;
    }
    block["collection_id"]
        .as_str()
        .or_else(|| block["format"]["collection_pointer"]["id"].as_str())
        .and_then(|id| records.collection(id))
        .map(|collection| to_plain(&collection["name"], records))
        .unwrap_or_default()
}

/// What a page, user, date or equation mention reads as. None for text that is not one.
fn mention(segment: &Segment<'_>, records: &Records, markdown: bool) -> Option<String> {
    if let Some(id) = mark_argument(segment.marks, "p").and_then(Value::as_str) {
        let title = records
            .block(id)
            .map(|block| flat(&block["properties"]["title"]))
            .filter(|title| !title.trim().is_empty())
            .unwrap_or_else(|| "page".into());
        return Some(if markdown {
            format!("[{title}]({})", page_url(id))
        } else {
            title
        });
    }
    if let Some(id) = mark_argument(segment.marks, "u").and_then(Value::as_str) {
        let name = records
            .user(id)
            .and_then(|user| user["name"].as_str())
            .filter(|name| !name.is_empty())
            .unwrap_or("user");
        return Some(format!("@{name}"));
    }
    if let Some(date) = mark_argument(segment.marks, "d") {
        return Some(date_text(date));
    }
    if let Some(latex) = mark_argument(segment.marks, "e").and_then(Value::as_str) {
        return Some(if markdown {
            format!("${latex}$")
        } else {
            latex.to_owned()
        });
    }
    let mentioned = mark_argument(segment.marks, "lm")?;
    let address = mentioned["href"].as_str()?;
    let title = mentioned["title"].as_str().unwrap_or(address);
    Some(if markdown {
        format!("[{title}]({address})")
    } else {
        title.to_owned()
    })
}

fn date_text(date: &Value) -> String {
    let part = |date_key: &str, time_key: &str| {
        let day = date[date_key].as_str()?;
        Some(match date[time_key].as_str() {
            Some(time) => format!("{day} {time}"),
            None => day.to_owned(),
        })
    };
    match (
        part("start_date", "start_time"),
        part("end_date", "end_time"),
    ) {
        (Some(start), Some(end)) => format!("{start} → {end}"),
        (Some(start), None) => start,
        _ => String::new(),
    }
}

/// `text` between markers, with its leading and trailing spaces left outside them: Markdown does
/// not read `** bold **` as bold.
fn wrap(text: &str, marker: &str) -> String {
    let trimmed = text.trim();
    if trimmed.is_empty() {
        return text.to_owned();
    }
    let lead = &text[..text.len() - text.trim_start().len()];
    let trail = &text[text.trim_end().len()..];
    format!("{lead}{marker}{trimmed}{marker}{trail}")
}

fn code_span(text: &str) -> String {
    if text.contains('`') {
        format!("`` {text} ``")
    } else {
        format!("`{text}`")
    }
}

fn link(text: &str, address: &str) -> String {
    let address = if address.starts_with('/') {
        format!(
            "https://www.notion.so/{}",
            compact(address.trim_start_matches('/'))
        )
    } else {
        address.to_owned()
    };
    let address = address.replace(' ', "%20").replace(')', "%29");
    if text.trim().is_empty() {
        address
    } else {
        format!("[{text}]({address})")
    }
}
