//! What a readback is checked against: every planned block is there, with its words, its links
//! and, for a table, its columns and rows. The issues name what is missing and nothing else.

use serde_json::Value;

use super::{
    plan::{Expect, Planned, PlannedRow},
    records::Records,
    richtext::{count_links, flat},
};

/// What is wrong in a readback of `planned`; empty when it is all there.
pub(super) fn check(planned: &[Planned], records: &Records) -> Vec<String> {
    let mut issues = Vec::new();
    for item in planned {
        check_block(item, records, &mut issues);
    }
    issues
}

fn check_block(item: &Planned, records: &Records, issues: &mut Vec<String>) {
    let Some(block) = records.alive_block(&item.id) else {
        issues.push(format!("Missing {}", describe(item)));
        return;
    };
    match &item.expect {
        Expect::Text(words) => {
            let title = &block["properties"]["title"];
            if squash(&flat(title)) != squash(words) {
                issues.push(format!(
                    "The words of {} differ from what was written",
                    describe(item)
                ));
            } else if count_links(title) < item.links {
                let lost = item.links - count_links(title);
                issues.push(format!(
                    "{} lost {lost} of its {} link(s)",
                    describe(item),
                    item.links
                ));
            }
        }
        Expect::Table { columns, rows } => {
            check_table(item, block, *columns, rows, records, issues)
        }
        Expect::Nothing => {}
    }
    for child in &item.children {
        check_block(child, records, issues);
    }
}

fn check_table(
    item: &Planned,
    block: &Value,
    columns: usize,
    rows: &[PlannedRow],
    records: &Records,
    issues: &mut Vec<String>,
) {
    let order: Vec<&str> = block["format"]["table_block_column_order"]
        .as_array()
        .map(|order| order.iter().filter_map(Value::as_str).collect())
        .unwrap_or_default();
    if order.len() != columns {
        issues.push(format!(
            "The {} has {} column(s), where {columns} were written",
            describe(item),
            order.len()
        ));
    }
    let (mut missing, mut differing, mut lost) = (Vec::new(), Vec::new(), 0);
    for (number, row) in rows.iter().enumerate() {
        let Some(found) = records.alive_block(&row.id) else {
            missing.push(number + 1);
            continue;
        };
        let mut found_links = 0;
        for (at, expected) in row.cells.iter().enumerate() {
            let cell = order
                .get(at)
                .map_or(&Value::Null, |column| &found["properties"][*column]);
            found_links += count_links(cell);
            if squash(&flat(cell)) != squash(expected) {
                differing.push(format!("row {} column {}", number + 1, at + 1));
            }
        }
        lost += row.links.saturating_sub(found_links);
    }
    if !missing.is_empty() {
        issues.push(format!(
            "Missing {} of {} row(s) of the {} (row {})",
            missing.len(),
            rows.len(),
            describe(item),
            join_numbers(&missing)
        ));
    }
    if !differing.is_empty() {
        let shown: Vec<&str> = differing.iter().take(4).map(String::as_str).collect();
        issues.push(format!(
            "The words of {} cell(s) of the {} differ from what was written ({})",
            differing.len(),
            describe(item),
            shown.join(", ")
        ));
    }
    if lost > 0 {
        issues.push(format!("The {} lost {lost} link(s)", describe(item)));
    }
}

fn join_numbers(numbers: &[usize]) -> String {
    let shown: Vec<String> = numbers.iter().take(6).map(usize::to_string).collect();
    let more = if numbers.len() > shown.len() {
        ", …"
    } else {
        ""
    };
    format!("{}{more}", shown.join(", "))
}

/// A block as an issue names it: what it is and how it starts.
fn describe(item: &Planned) -> String {
    let name = match item.kind {
        "text" => "paragraph",
        "header" | "sub_header" | "sub_sub_header" => "heading",
        "bulleted_list" => "bulleted list item",
        "numbered_list" => "numbered list item",
        "to_do" => "to-do item",
        "quote" => "quote",
        "code" => "code block",
        "divider" => "divider",
        "table" => "table",
        other => other,
    };
    match &item.expect {
        Expect::Text(words) if !words.trim().is_empty() => format!("{name} \"{}\"", snippet(words)),
        Expect::Table { columns, rows } => {
            let first = rows
                .first()
                .and_then(|row| row.cells.first())
                .map_or("", String::as_str);
            format!(
                "{name} of {} row(s) and {columns} column(s) starting \"{}\"",
                rows.len(),
                snippet(first)
            )
        }
        _ => name.to_owned(),
    }
}

fn snippet(words: &str) -> String {
    let squashed = squash(words);
    let mut shown: String = squashed.chars().take(40).collect();
    if squashed.chars().count() > 40 {
        shown.push('…');
    }
    shown
}

/// Words with their spacing made uniform, so that the way a title is spaced does not matter.
pub(super) fn squash(text: &str) -> String {
    text.split_whitespace().collect::<Vec<_>>().join(" ")
}
