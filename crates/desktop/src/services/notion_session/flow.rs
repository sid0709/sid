//! `notion_create_page` and `notion_insert`: one transaction each, planned so that a call made
//! again writes nothing, then a readback that says what was stored and what is missing.

use serde_json::{Value, json};

use super::{
    WRITE_ENDPOINT,
    api::{Fetcher, not_visible},
    args::{notion_id, page_url, required_text},
    ids::derive_id,
    parse::{Node, block_count, parse_markdown, wanted_links, wanted_tables},
    plan::{Placement, Planned, Writer},
    records::{Records, alive, block_type, content, key_names},
    render::render_page,
    richtext::{Stats, title_of},
    time::now_millis,
    verify::{check, squash},
};

const RETRY_NOTE: &str =
    "Read the destination to check whether the write took effect before retrying.";

pub(super) fn create_page(fetcher: &Fetcher<'_>, args: &Value) -> Result<Value, String> {
    let parent = notion_id(args, "parent_page_id")?;
    let title = required_text(args, "title", 2000)?;
    let markdown = required_text(args, "markdown", 48_000)?;
    let nodes = parse_markdown(markdown)?;
    // The page's ID is a function of what it is: a call made again finds the page it made.
    let page_id = derive_id(&["page", &parent, title, markdown]);
    let now = now_millis();
    let mut records = Records::default();
    fetcher.sync_into(&mut records, &[("block", &parent), ("block", &page_id)])?;
    let existing = records.alive_block(&page_id).is_some();
    let (planned, wrote) = if existing {
        (
            Writer::new("", &page_id, now).blocks(&nodes, &page_id, ""),
            false,
        )
    } else {
        let parent_block = writable_page(&records, &parent)?;
        let mut writer = Writer::new(&space_of(parent_block)?, &page_id, now);
        writer.page(&page_id, &parent, title);
        let top = writer.blocks(&nodes, &page_id, "");
        writer.place(&page_id, &ids_of(&top), &Placement::Append { after: None });
        let after = content(parent_block).last().map(|id| (*id).to_owned());
        writer.place(
            &parent,
            std::slice::from_ref(&page_id),
            &Placement::Append { after },
        );
        writer.touch(&parent);
        submit(fetcher, &writer.transaction())?;
        (top, true)
    };
    let outcome = Outcome {
        page_id: &page_id,
        title: Some(title),
        planned: &planned,
        nodes: &nodes,
        wrote,
        existing,
        position: None,
        removed: &[],
    };
    Ok(report(fetcher, &outcome))
}

pub(super) fn insert(fetcher: &Fetcher<'_>, args: &Value) -> Result<Value, String> {
    let page = notion_id(args, "page_id")?;
    let markdown = required_text(args, "markdown", 48_000)?;
    let position = args["position"]
        .as_str()
        .filter(|position| matches!(*position, "start" | "end"))
        .ok_or("Choose start or end for the insertion position.")?;
    let nodes = parse_markdown(markdown)?;
    if nodes.is_empty() {
        return Err("The markdown has no content to insert.".into());
    }
    // The blocks' IDs are a function of the page, the position and the markdown: the first one
    // being there says this call was made before.
    let seed = derive_id(&["insert", &page, position, markdown]);
    let first = derive_id(&["block", &seed, "0"]);
    let now = now_millis();
    let mut records = Records::default();
    fetcher.sync_into(&mut records, &[("block", &page), ("block", &first)])?;
    let existing = records.alive_block(&first).is_some();
    let (planned, wrote) = if existing {
        (Writer::new("", &seed, now).blocks(&nodes, &page, ""), false)
    } else {
        let page_block = writable_page(&records, &page)?;
        let children = content(page_block);
        let placement = if position == "start" {
            Placement::Prepend {
                before: children.first().map(|id| (*id).to_owned()),
            }
        } else {
            Placement::Append {
                after: children.last().map(|id| (*id).to_owned()),
            }
        };
        let mut writer = Writer::new(&space_of(page_block)?, &seed, now);
        let top = writer.blocks(&nodes, &page, "");
        writer.place(&page, &ids_of(&top), &placement);
        writer.touch(&page);
        submit(fetcher, &writer.transaction())?;
        (top, true)
    };
    let outcome = Outcome {
        page_id: &page,
        title: None,
        planned: &planned,
        nodes: &nodes,
        wrote,
        existing,
        position: Some(position),
        removed: &[],
    };
    Ok(report(fetcher, &outcome))
}

pub(super) fn ids_of(planned: &[Planned]) -> Vec<String> {
    planned.iter().map(|item| item.id.clone()).collect()
}

/// A page that may take children: there, not in the trash, a page.
pub(super) fn writable_page<'a>(records: &'a Records, id: &str) -> Result<&'a Value, String> {
    let block = records.block(id).ok_or_else(|| not_visible("page", id))?;
    if !alive(block) {
        return Err(format!("The page {id} is in the trash."));
    }
    match block_type(block) {
        "page" => Ok(block),
        other => Err(format!("{id} is a {other} block. Give the ID of a page.")),
    }
}

pub(super) fn space_of(page: &Value) -> Result<String, String> {
    page["space_id"].as_str().map(str::to_owned).ok_or_else(|| {
        format!(
            "The page record has no space_id (keys: {})",
            key_names(page)
        )
    })
}

/// Sends the one transaction. A write is never sent again by this module: when it fails, how far
/// it got is not known.
pub(super) fn submit(fetcher: &Fetcher<'_>, body: &Value) -> Result<(), String> {
    let response = fetcher
        .post(WRITE_ENDPOINT, body)
        .map_err(|error| format!("{} {RETRY_NOTE}", sentence(&error)))?;
    if response.get("errorId").is_some() {
        let name = response["name"].as_str().unwrap_or("error");
        let message = response["message"].as_str().unwrap_or("no message");
        return Err(format!(
            "{WRITE_ENDPOINT} answered {name}: {message} {RETRY_NOTE}"
        ));
    }
    Ok(())
}

/// `text` as a sentence: ended with a full stop, so that a note can follow it.
fn sentence(text: &str) -> String {
    let text = text.trim_end();
    if text.ends_with(['.', '!', '?']) {
        text.to_owned()
    } else {
        format!("{text}.")
    }
}

pub(super) struct Outcome<'a> {
    pub page_id: &'a str,
    /// The title that was asked for, when the call names one.
    pub title: Option<&'a str>,
    pub planned: &'a [Planned],
    pub nodes: &'a [Node],
    pub wrote: bool,
    pub existing: bool,
    /// Where an insert was asked to put its blocks.
    pub position: Option<&'a str>,
    /// The blocks the write took out, which a readback must no longer find.
    pub removed: &'a [String],
}

/// Reads the page back and says whether everything planned is there.
pub(super) fn report(fetcher: &Fetcher<'_>, outcome: &Outcome<'_>) -> Value {
    let mut issues = Vec::new();
    let mut readback = Value::Null;
    let mut found_title = String::new();
    match fetcher.load_page(outcome.page_id) {
        Ok(records) => {
            match records.alive_block(outcome.page_id) {
                Some(page) => {
                    found_title = title_of(page, &records);
                    if let Some(asked) = outcome.title
                        && squash(&found_title) != squash(asked)
                    {
                        issues.push(format!(
                            "The title is \"{found_title}\", where \"{asked}\" was written"
                        ));
                    }
                }
                None => issues.push("The page is not in the readback".to_owned()),
            }
            let problems = check(outcome.planned, &records);
            let all_there = problems.is_empty();
            issues.extend(problems);
            let kept = outcome
                .removed
                .iter()
                .filter(|id| records.alive_block(id).is_some())
                .count();
            if kept > 0 {
                issues.push(format!(
                    "{kept} block(s) that were to be taken out are still on the page"
                ));
            }
            if all_there && outcome.wrote {
                issues.extend(misplaced(outcome, &records));
            }
            let mut stats = Stats::default();
            let rendered = render_page(&records, outcome.page_id, &mut stats);
            readback = json!({
                "title": found_title,
                "markdown": rendered.markdown,
                "tables": stats.tables,
                "links": stats.links,
                "truncated": rendered.truncated,
            });
        }
        Err(error) => issues.push(format!("The readback failed: {error}")),
    }
    let mut out = json!({
        "page_id": outcome.page_id,
        "url": page_url(outcome.page_id),
        "title": found_title,
        "verified": issues.is_empty(),
        "issues": issues,
        "readback": readback,
        "requested": {
            "blocks": block_count(outcome.nodes),
            "tables": wanted_tables(outcome.nodes),
            "links": wanted_links(outcome.nodes),
        },
        "written": outcome.wrote,
        "already_present": outcome.existing,
    });
    if outcome.existing {
        out["note"] = json!(
            "An identical request was made before, so nothing was written this time. The issues \
             are what that earlier write left undone: add only those with notion_insert."
        );
    }
    out
}

/// Whether the blocks an insert wrote are at the start or the end of the page, as asked.
fn misplaced(outcome: &Outcome<'_>, records: &Records) -> Option<String> {
    let position = outcome.position?;
    let order = records.alive_block(outcome.page_id).map(content)?;
    let wanted: Vec<&str> = outcome
        .planned
        .iter()
        .map(|item| item.id.as_str())
        .collect();
    let at = if position == "start" {
        0
    } else {
        order.len().checked_sub(wanted.len())?
    };
    let found = order.get(at..at + wanted.len())?;
    (found != wanted.as_slice())
        .then(|| format!("The inserted blocks are not at the {position} of the page"))
}
