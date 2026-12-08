//! The person's Notion pages, read and written through the requests the Notion web app itself
//! makes, in the browser session they are already signed in with, with no page opened.
//!
//! This module is logic only. The session is behind [`Transport`], which owns the cookies and
//! the headers, so nothing here ever sees a credential. The tools have the names and the
//! arguments of the official-API tools (`services/mcp/notion.rs`), so that the Notion skill of
//! sid-harness applies to either.
//!
//! Notion's internal API is not documented. The read requests are the ones the maintained
//! open-source client sends; `api.rs` and `plan.rs` say which request shapes have and have not
//! been run against a live workspace. A shape that does not match shows up as an error that
//! names the request and the keys the answer had.

mod api;
mod args;
mod filter;
mod flow;
mod ids;
mod inline;
mod page;
mod parse;
mod plan;
mod query;
mod records;
mod render;
mod replace;
mod richtext;
mod search;
mod time;
mod verify;

#[cfg(test)]
pub(crate) mod tests;

use std::collections::BTreeMap;

use serde_json::{Value, json};

use crate::services::mcp::ToolDetails;

use api::Fetcher;

/// The sites whose pages these tools give the content of (registrable domains): a run does not begin on them, and its way in is the
/// tools (`Tool::reaches` of sid-harness).
pub(crate) const SITES: [&str; 2] = ["notion.so", "notion.com"];

/// The one request that writes. The web app sends every change to the blocks of a space through
/// `saveTransactionsFanout`, as `{ requestId, transactions: [...] }` (read out of the web app's own
/// scripts, 2026-12-08). The name this module first used, `submitTransaction`, is no request of the
/// web app: a live run answered it with HTTP 404 and nothing was written. A write goes through this
/// name only, and a transport never sends it twice on its own.
pub(crate) const WRITE_ENDPOINT: &str = "saveTransactionsFanout";

/// What a call may know of the run it is made in.
#[derive(Clone, Copy, Default)]
pub(crate) struct Run {
    /// From when a block counts as written by this run: its `created_time`, in the milliseconds since 1970 that Notion
    /// keeps it in. `notion_replace` takes back only what was written since. Nothing known (0) counts every block.
    pub since: u64,
}

impl Run {
    /// A run that begins now. A minute of margin goes to the difference between this computer's clock and Notion's.
    pub(crate) fn begun_now() -> Self {
        Self {
            since: time::now_millis().saturating_sub(60_000),
        }
    }
}

/// The signed-in browser session. `endpoint` is the bare name of a request under `/api/v3/`
/// (`loadPageChunk`, [`WRITE_ENDPOINT`], …) and `body` its JSON body. The answer is the parsed
/// JSON body of a 2xx response; anything else is an error with a message fit to show.
pub(crate) trait Transport {
    fn post(&self, endpoint: &str, body: &Value) -> Result<Value, String>;
}

fn details(description: &str, properties: Value, required: &[&str]) -> ToolDetails {
    ToolDetails {
        description: description.to_owned(),
        input_schema: Some(json!({
            "type": "object",
            "properties": properties,
            "required": required,
            "additionalProperties": false,
        })),
    }
}

pub(crate) fn catalog() -> BTreeMap<String, ToolDetails> {
    let string = json!({ "type": "string" });
    [
        ("notion_search", details(
            "Find pages in the Notion workspaces the signed-in browser can open, by title and content, \
             with no page opened. An empty query lists recently edited pages. Every workspace is \
             searched and each result names its space; pass space (a workspace name or ID, apostrophe \
             style and case ignored) when the work belongs to one workspace. Each result has an ID \
             and a url, either of which notion_page takes.",
            json!({ "query": string, "space": string, "cursor": string }),
            &[],
        )),
        ("notion_page", details(
            "Read a Notion page the signed-in browser can open, with no page opened. view markdown \
             returns the title and the body (tables as pipe tables, links kept, child pages as links); \
             view properties returns the page's fields and metadata. page_id is a Notion ID or a \
             notion.so page link.",
            json!({ "page_id": string, "view": { "enum": ["properties", "markdown"] } }),
            &["page_id", "view"],
        )),
        ("notion_query", details(
            "Read the rows of a Notion database the signed-in browser can open: every row (a hundred \
             are asked for, then more while the database has more, up to ten thousand; a note names \
             how many were read if it has more still). data_source_id is the database page's ID or \
             link. filter is optional and applied to the rows read, by property name: \
             {\"property\":\"Status\",\"equals\":\"Done\"}; also contains, does_not_equal, \
             does_not_contain, starts_with, ends_with.",
            json!({ "data_source_id": string, "filter": { "type": "object" }, "cursor": string }),
            &["data_source_id"],
        )),
        ("notion_create_page", details(
            "Create a titled child of the specified Notion page, with its full markdown body in one \
             request. Pipe tables become real tables and [text](url) links are kept. Making the same \
             request again does not create a second page. Returns the page URL and a readback with \
             verified and issues: when verified is false, add only what the issues name, with \
             notion_insert.",
            json!({ "parent_page_id": string, "title": string, "markdown": string }),
            &["parent_page_id", "title", "markdown"],
        )),
        ("notion_replace", details(
            "Change or take out text this run wrote on a Notion page, in place: the text old is replaced by \
             new, or taken out when new is empty. Use it to mend a page you wrote (a line that turned out \
             wrong, a mark of done put there too soon), never to add a correction above or below it. old is \
             copied from notion_page's Markdown: a few words of one block, or whole blocks one after another; \
             it must be on the page once, so give enough of it to be found once. Only what this run wrote can \
             be changed: text that was on the page before is left alone (add to the page with notion_insert \
             instead). Returns a readback with verified and issues.",
            json!({ "page_id": string, "old": string, "new": string }),
            &["page_id", "old", "new"],
        )),
        ("notion_insert", details(
            "Insert a markdown section at the start or end of an identified Notion page. Pipe tables \
             become real tables. Making the same insert again writes nothing twice. Returns a readback \
             with verified and issues. After an uncertain outcome read the page before retrying.",
            json!({ "page_id": string, "markdown": string, "position": { "enum": ["start", "end"] } }),
            &["page_id", "markdown", "position"],
        )),
    ]
    .into_iter()
    .map(|(name, details)| (name.to_owned(), details))
    .collect()
}

/// Whether a tool only reads.
pub(crate) fn is_read(tool: &str) -> bool {
    matches!(tool, "notion_search" | "notion_page" | "notion_query")
}

/// Runs a tool in the signed-in session, in a run that began at no known time (what the tests of the tools do). The answer is a
/// JSON object for the model.
#[cfg(test)]
pub(crate) fn call(transport: &dyn Transport, tool: &str, args: &Value) -> Result<Value, String> {
    call_in(transport, tool, args, &Run::default())
}

/// Runs a tool in the signed-in session, in `run`. The answer is a JSON object for the model.
pub(crate) fn call_in(
    transport: &dyn Transport,
    tool: &str,
    args: &Value,
    run: &Run,
) -> Result<Value, String> {
    if !args.is_object() {
        return Err("Provide an object of arguments.".into());
    }
    let fetcher = Fetcher::new(transport);
    match tool {
        "notion_search" => search::run(&fetcher, args),
        "notion_page" => page::run(&fetcher, args),
        "notion_query" => query::run(&fetcher, args),
        "notion_create_page" => flow::create_page(&fetcher, args),
        "notion_insert" => flow::insert(&fetcher, args),
        "notion_replace" => replace::run(&fetcher, args, run),
        _ => Err("This Notion tool is unavailable.".into()),
    }
}
