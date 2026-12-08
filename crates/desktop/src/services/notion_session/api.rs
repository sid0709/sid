//! The read requests this module sends to Notion's internal API, and the walk that gathers a
//! whole page. Each body is a small pure function, so a shape that Notion changes is one edit.
//!
//! Evidence for each shape: `loadPageChunk`, `syncRecordValuesMain` and the envelope of
//! `queryCollection` match the maintained open-source client (NotionX/react-notion-x,
//! `notion-client`, API base `https://app.notion.com/api/v3`). `getSpaces` and the signed-in
//! `search` below are written from memory and have NOT been run against a live workspace.

use std::collections::BTreeSet;

use serde_json::{Value, json};

use super::{
    Transport,
    records::{Records, block_type, content, key_names},
};

/// Rounds of fetching the children of blocks a page chunk did not carry, and how many blocks a
/// page may grow to: ceilings against a loop in the data or a runaway, far above any page a person
/// writes. A page was once read only to its first 2000 blocks, and what came of it was taken for
/// the whole page.
const MAX_ROUNDS: usize = 64;
const BATCH: usize = 100;
const MAX_BLOCKS: usize = 20_000;

/// VERIFIED against notion-client: the first chunk of a page and what it holds.
pub(super) fn load_page_chunk_body(page_id: &str) -> Value {
    json!({
        "pageId": page_id,
        "limit": 100,
        "chunkNumber": 0,
        "cursor": { "stack": [] },
        "verticalColumns": false,
    })
}

/// VERIFIED against notion-client (`getBlocks`): records by table and id, at their latest
/// version.
pub(super) fn sync_records_body(requests: &[(&str, &str)]) -> Value {
    json!({
        "requests": requests
            .iter()
            .map(|(table, id)| json!({ "table": table, "id": id, "version": -1 }))
            .collect::<Vec<_>>(),
    })
}

/// UNVERIFIED (from memory): the spaces the signed-in user belongs to.
pub(super) fn get_spaces_body() -> Value {
    json!({})
}

/// VERIFIED against a live workspace (2026-12-07): a search for a word, sorted by relevance, is
/// answered with the pages found and the records of their blocks.
pub(super) fn sort_relevance() -> Value {
    json!({ "field": "relevance" })
}

/// UNVERIFIED (from memory): what was edited last, newest first. A live run found the field alone,
/// with an empty query, refused with HTTP 400 (ValidationError), so the direction the web app
/// names with it is sent; `notion_search` falls back to `sort_relevance` when this is refused too.
pub(super) fn sort_last_edited() -> Value {
    json!({ "field": "lastEdited", "direction": "desc" })
}

/// The quick-find search of one space, as the signed-in web app sends it (VERIFIED against a live
/// workspace for a word and `sort_relevance`; notion-client sends only the public-ancestor
/// variant). An empty query asks for what was edited last.
pub(super) fn search_body(query: &str, space_id: &str, sort: &Value, limit: u64) -> Value {
    json!({
        "type": "BlocksInSpace",
        "query": query,
        "spaceId": space_id,
        "limit": limit,
        "filters": {
            "isDeletedOnly": false,
            "excludeTemplates": false,
            "isNavigableOnly": false,
            "requireEditPermissions": false,
            "ancestors": [],
            "createdBy": [],
            "editedBy": [],
            "lastEditedTime": {},
            "createdTime": {},
        },
        "sort": sort,
        "source": "quick_find",
    })
}

/// The envelope is VERIFIED against notion-client; the loader is its default one (a single
/// `results` reducer) without the view's own filters and sorts.
pub(super) fn query_collection_body(collection_id: &str, view_id: &str, limit: u64) -> Value {
    json!({
        "collection": { "id": collection_id },
        "collectionView": { "id": view_id },
        "source": { "type": "collection", "id": collection_id },
        "loader": {
            "type": "reducer",
            "reducers": {
                "collection_group_results": {
                    "type": "results",
                    "limit": limit,
                    "loadContentCover": false,
                },
            },
            "sort": [],
            "filter": { "filters": [], "operator": "and" },
            "searchQuery": "",
            "userTimeZone": "UTC",
        },
    })
}

/// A message for a response that lacks what was expected: it names the request and the keys the
/// response did have, never their values.
pub(super) fn missing(endpoint: &str, what: &str, response: &Value) -> String {
    format!(
        "{endpoint} answered without {what} (keys: {})",
        key_names(response)
    )
}

/// The request that is not visible to the signed-in session.
pub(super) fn not_visible(what: &str, id: &str) -> String {
    format!(
        "Notion has no {what} {id} visible to this session: the ID is wrong, it is not shared with \
         the signed-in account, or the browser is signed out."
    )
}

pub(super) struct Fetcher<'a> {
    transport: &'a dyn Transport,
}

impl<'a> Fetcher<'a> {
    pub(super) fn new(transport: &'a dyn Transport) -> Self {
        Self { transport }
    }

    pub(super) fn post(&self, endpoint: &str, body: &Value) -> Result<Value, String> {
        self.transport.post(endpoint, body)
    }

    /// Reads records by table and id into `records`.
    pub(super) fn sync_into(
        &self,
        records: &mut Records,
        requests: &[(&str, &str)],
    ) -> Result<(), String> {
        if requests.is_empty() {
            return Ok(());
        }
        let response = self.post("syncRecordValuesMain", &sync_records_body(requests))?;
        let map = response
            .get("recordMap")
            .filter(|map| map.is_object())
            .ok_or_else(|| missing("syncRecordValuesMain", "recordMap", &response))?;
        records.absorb(map);
        Ok(())
    }

    /// A page and everything under it: the first chunk, then the children it did not carry, round
    /// by round, until none is left or the page is as large as a read goes.
    pub(super) fn load_page(&self, page_id: &str) -> Result<Records, String> {
        let response = self.post("loadPageChunk", &load_page_chunk_body(page_id))?;
        let map = response
            .get("recordMap")
            .filter(|map| map.is_object())
            .ok_or_else(|| missing("loadPageChunk", "recordMap", &response))?;
        let mut records = Records::default();
        records.absorb(map);
        if records.block(page_id).is_none() {
            return Err(not_visible("page", page_id));
        }
        let mut asked = BTreeSet::new();
        for _ in 0..MAX_ROUNDS {
            let mut missing = missing_children(&records, page_id, &asked);
            missing.truncate(MAX_BLOCKS.saturating_sub(records.len()));
            if missing.is_empty() {
                break;
            }
            for batch in missing.chunks(BATCH) {
                asked.extend(batch.iter().cloned());
                let requests: Vec<(&str, &str)> =
                    batch.iter().map(|id| ("block", id.as_str())).collect();
                self.sync_into(&mut records, &requests)?;
            }
        }
        Ok(records)
    }
}

/// The children, under `root`, that no response has carried yet and that were not asked for. A
/// child page or database is a link, so what is under it is not walked; a block met twice is
/// walked once, so a loop in the data ends.
fn missing_children(records: &Records, root: &str, asked: &BTreeSet<String>) -> Vec<String> {
    let mut missing = BTreeSet::new();
    let mut seen = BTreeSet::new();
    let mut stack = vec![root.to_owned()];
    while let Some(id) = stack.pop() {
        if !seen.insert(id.clone()) {
            continue;
        }
        let Some(block) = records.alive_block(&id) else {
            continue;
        };
        let linked = matches!(
            block_type(block),
            "page" | "collection_view_page" | "collection_view"
        );
        if linked && id != root {
            continue;
        }
        for child in content(block) {
            if records.block(child).is_some() {
                stack.push(child.to_owned());
            } else if !asked.contains(child) {
                missing.insert(child.to_owned());
            }
        }
    }
    missing.into_iter().collect()
}
