//! `notion_replace`: text this run wrote on a page, changed or taken out, in one transaction.
//!
//! A run that writes to a page it can only add to cannot mend a mistake: a line written too soon stays, and a correction
//! beside it makes the page say two things (a live run, 2026-12-08, ended with its record page holding three versions of
//! its own summary, the first still headed "done" over a result it had since found partial). This tool is how a run takes
//! back its own words.
//!
//! The page is read as Markdown, the text is found in it as `notion_page` shows it, the children of the page that hold it
//! are written again from the changed Markdown, and the old ones go to the trash. A run takes back what it wrote and
//! nothing else: a block that was on the page before the run began is left alone, and so is a block of a kind that
//! Markdown cannot say (a child page, a database, a picture), which would be lost in the writing again.

use serde_json::{Value, json};

use super::{
    Run,
    api::Fetcher,
    args::{notion_id, page_url, required_text},
    flow::{Outcome, ids_of, report, space_of, submit, writable_page},
    ids::derive_id,
    parse::parse_markdown,
    plan::{Placement, Writer},
    records::{Records, block_type, content},
    render::{Unit, render_page, render_units},
    richtext::Stats,
    time::now_millis,
    verify::squash,
};

/// The kinds of block that Markdown says and `parse_markdown` makes again, so that a block of one of them is written again
/// with nothing lost, and the rows of a table that goes with it.
const REWRITABLE: [&str; 12] = [
    "text",
    "header",
    "sub_header",
    "sub_sub_header",
    "bulleted_list",
    "numbered_list",
    "to_do",
    "quote",
    "code",
    "divider",
    "table",
    "table_row",
];

const NOT_FOUND: &str = "That text is not on the page as notion_page shows it. Copy it from the page's Markdown: a few words of one block, or whole blocks one after another. If an earlier call took it out, it is already gone: read the page to see.";

pub(super) fn run(fetcher: &Fetcher<'_>, args: &Value, run: &Run) -> Result<Value, String> {
    let page = notion_id(args, "page_id")?;
    let old = required_text(args, "old", 400_000)?;
    let new = match args.get("new") {
        Some(Value::String(text)) if text.len() <= 48_000 => text.as_str(),
        _ => {
            return Err("Provide new: the text that takes the place of old, at most 48000 bytes, or an empty text to take old out.".into());
        }
    };
    let records = fetcher.load_page(&page)?;
    let page_block = writable_page(&records, &page)?;
    // The blocks' IDs are a function of the page, the text and what replaces it: the first one being there says this call
    // was made before, and then the text it replaced is no longer there to be found.
    let seed = derive_id(&["replace", &page, &squash(old), new]);
    if records
        .alive_block(&derive_id(&["block", &seed, "0"]))
        .is_some()
    {
        return Ok(already(&records, &page));
    }
    let units = render_units(&records, &page);
    let hit = find(&units, old)?;
    let covered = &units[hit.first..=hit.last];
    // Every block that goes, the children of the page first and what is under them after; and whether each is this run's.
    let (mut roots, mut under) = (Vec::new(), Vec::new());
    for unit in covered {
        roots.push(unit.id.clone());
        collect(&records, &unit.id, run, &mut under)?;
    }
    let combined = format!("{}{}{}", hit.prefix, new, hit.suffix);
    let nodes = if new.trim().is_empty() && !combined.chars().any(char::is_alphanumeric) {
        Vec::new()
    } else {
        parse_markdown(&combined)?
    };
    let mut writer = Writer::new(&space_of(page_block)?, &seed, now_millis());
    let top = writer.blocks(&nodes, &page, "");
    if !top.is_empty() {
        writer.place(
            &page,
            &ids_of(&top),
            &Placement::Prepend {
                before: Some(covered[0].id.clone()),
            },
        );
    }
    for id in &roots {
        writer.remove(&page, id);
    }
    for id in under.iter().filter(|id| !roots.contains(id)) {
        writer.bury(id);
    }
    writer.touch(&page);
    submit(fetcher, &writer.transaction())?;
    let outcome = Outcome {
        page_id: &page,
        title: None,
        planned: &top,
        nodes: &nodes,
        wrote: true,
        existing: false,
        position: None,
        removed: &under,
    };
    let mut out = report(fetcher, &outcome);
    out["removed_blocks"] = json!(under.len());
    Ok(out)
}

/// What an identical call that was made before left on the page.
fn already(records: &Records, page: &str) -> Value {
    let mut stats = Stats::default();
    let rendered = render_page(records, page, &mut stats);
    json!({
        "page_id": page,
        "url": page_url(page),
        "verified": true,
        "issues": [],
        "written": false,
        "already_present": true,
        "note": "An identical replacement was made before, so nothing was written this time.",
        "readback": { "markdown": rendered.markdown, "truncated": rendered.truncated },
    })
}

/// Where the text asked for is on the page.
struct Hit {
    /// The first and the last child of the page that hold a part of it.
    first: usize,
    last: usize,
    /// What the first of them says before the text, and the last of them after it.
    prefix: String,
    suffix: String,
}

/// Finds `old` in the children of the page, as `notion_page` shows them: whatever the lines and the spaces between its
/// words were. It must be there once.
fn find(units: &[Unit], old: &str) -> Result<Hit, String> {
    let needle: Vec<char> = squash(old).chars().collect();
    if needle.is_empty() {
        return Err("old holds no text.".into());
    }
    // The words of the page with their spacing made uniform (as `squash` does), each kept with where it came from.
    let mut words: Vec<char> = Vec::new();
    let mut from: Vec<(usize, usize)> = Vec::new();
    for (number, unit) in units.iter().enumerate() {
        for (at, letter) in unit.text.char_indices() {
            if letter.is_whitespace() {
                if words.last().is_some_and(|last| *last != ' ') {
                    words.push(' ');
                    from.push((number, at));
                }
            } else {
                words.push(letter);
                from.push((number, at));
            }
        }
        if words.last().is_some_and(|last| *last != ' ') {
            words.push(' ');
            from.push((number, unit.text.len()));
        }
    }
    let mut found = Vec::new();
    if words.len() >= needle.len() {
        for start in 0..=words.len() - needle.len() {
            if words[start] == needle[0] && words[start..start + needle.len()] == needle[..] {
                found.push(start);
            }
        }
    }
    let start = match found.as_slice() {
        [] => return Err(NOT_FOUND.into()),
        [only] => *only,
        many => {
            return Err(format!(
                "That text is on the page {} times. Give more of the words around it, so that it is found once.",
                many.len()
            ));
        }
    };
    let (first, begins) = from[start];
    let (last, ends) = from[start + needle.len() - 1];
    let after = ends
        + units[last].text[ends..]
            .chars()
            .next()
            .map_or(0, char::len_utf8);
    Ok(Hit {
        first,
        last,
        prefix: units[first].text[..begins].to_owned(),
        suffix: units[last].text[after..].to_owned(),
    })
}

/// Adds `id` and what is under it to `out`, after asking of each block whether this run may take it back: it is a kind that
/// Markdown says, and it was written since the run began.
fn collect(records: &Records, id: &str, run: &Run, out: &mut Vec<String>) -> Result<(), String> {
    let Some(block) = records.alive_block(id) else {
        return Ok(());
    };
    let kind = block_type(block);
    if !REWRITABLE.contains(&kind) {
        return Err(format!(
            "The text reaches a {kind} block, which Markdown cannot say, so this tool does not write it again. Change the words around it, or leave it as it is."
        ));
    }
    if created(block) < run.since {
        return Err(
            "The text was on the page before this run began, and a run changes only what it wrote itself. Leave it as it is: add what is new with notion_insert, and say in your answer what you did not change."
                .into(),
        );
    }
    out.push(id.to_owned());
    for child in content(block) {
        collect(records, child, run, out)?;
    }
    Ok(())
}

/// When a block was made, in the milliseconds Notion stores; nothing known is the beginning of time.
fn created(block: &Value) -> u64 {
    let made = &block["created_time"];
    made.as_u64()
        .or_else(|| made.as_f64().map(|millis| millis.max(0.0) as u64))
        .unwrap_or(0)
}
