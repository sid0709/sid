//! The blocks of one write, planned: each block's ID, the operations that create it and attach
//! it to its parent, and what a readback must find of it.
//!
//! Evidence for the shapes in this file. A live run (2026-12-08) answered the first write, sent to
//! `submitTransaction`, with HTTP 404: that is no request of the web app. Read out of the web app's
//! own scripts (the copy its service worker keeps in the browser profile): a block is written by
//! `saveTransactionsFanout` with `{ requestId, transactions: [{ id, spaceId, debug, operations }] }`;
//! an operation is `{ pointer: { table, id, spaceId }, path, command, args }`; a block is made by
//! `set` at path `[]`, edited by `update`, and put among its parent's children by `listAfter` or
//! `listBefore` at path `["content"]` with `{ id, after }` or `{ id, before }`; and the columns a
//! block record must have are `parent_id`, `parent_table`, `alive`, `type` and `space_id`.
//!
//! NOT yet run live: the fields of the table blocks and of the rows, and what Notion answers to a
//! write that it takes. A shape Notion does not accept comes back as an error for the one
//! transaction a call sends, which then writes nothing.

use serde_json::{Map, Value, json};

use super::{
    ids::{column_id, derive_id},
    inline::plain_rich,
    parse::{Kind, Node},
    richtext::{count_links, flat},
};

/// What a readback must find of a planned block.
pub(super) enum Expect {
    /// The words of its title.
    Text(String),
    Table {
        columns: usize,
        rows: Vec<PlannedRow>,
    },
    Nothing,
}

pub(super) struct PlannedRow {
    pub id: String,
    /// The words of each cell.
    pub cells: Vec<String>,
    pub links: usize,
}

pub(super) struct Planned {
    pub id: String,
    pub kind: &'static str,
    pub expect: Expect,
    /// The links its text holds.
    pub links: usize,
    pub children: Vec<Planned>,
}

/// Where new blocks go among their parent's children.
pub(super) enum Placement {
    /// After this child, or at the end of a parent with none.
    Append { after: Option<String> },
    /// Before this child, or in a parent with none.
    Prepend { before: Option<String> },
}

/// The operations of one transaction, built block by block.
pub(super) struct Writer {
    space: String,
    seed: String,
    now: u64,
    ops: Vec<Value>,
}

impl Writer {
    pub(super) fn new(space: &str, seed: &str, now: u64) -> Self {
        Self {
            space: space.to_owned(),
            seed: seed.to_owned(),
            now,
            ops: Vec::new(),
        }
    }

    /// The body of the one write request ([`super::WRITE_ENDPOINT`]) that writes everything planned.
    pub(super) fn transaction(self) -> Value {
        let nonce = self.now.to_string();
        json!({
            "requestId": derive_id(&["request", &self.seed, &nonce]),
            "transactions": [{
                "id": derive_id(&["transaction", &self.seed, &nonce]),
                "spaceId": self.space,
                "debug": { "userAction": "Sid.agent" },
                "operations": self.ops,
            }],
        })
    }

    fn op(&mut self, id: &str, path: &[&str], command: &str, args: Value) {
        self.ops.push(json!({
            "pointer": { "table": "block", "id": id, "spaceId": self.space },
            "path": path,
            "command": command,
            "args": args,
        }));
    }

    fn set_block(
        &mut self,
        id: &str,
        parent: &str,
        kind: &str,
        properties: Option<Value>,
        format: Option<Value>,
    ) {
        let mut args = json!({
            "id": id,
            "type": kind,
            "version": 1,
            "parent_id": parent,
            "parent_table": "block",
            "alive": true,
            "space_id": self.space,
            "created_time": self.now,
            "last_edited_time": self.now,
        });
        if let Some(properties) = properties {
            args["properties"] = properties;
        }
        if let Some(format) = format {
            args["format"] = format;
        }
        self.op(id, &[], "set", args);
    }

    /// A new page under `parent`. It is attached to the parent by `place`.
    pub(super) fn page(&mut self, id: &str, parent: &str, title: &str) {
        self.set_block(
            id,
            parent,
            "page",
            Some(json!({ "title": [[title]] })),
            None,
        );
    }

    /// Notes that a block was edited.
    pub(super) fn touch(&mut self, id: &str) {
        let now = self.now;
        self.op(id, &[], "update", json!({ "last_edited_time": now }));
    }

    /// Takes `id` out of the children of `parent` and puts it in the trash, as the web app does for a block a person
    /// deletes: the block is marked not alive, and its ID leaves the parent's list of children. (Read out of the web
    /// app's own scripts, 2026-12-08: `listRemove` on the parent, `alive: false` on the block.)
    pub(super) fn remove(&mut self, parent: &str, id: &str) {
        self.bury(id);
        self.op(parent, &["content"], "listRemove", json!({ "id": id }));
    }

    /// Puts `id` in the trash, for a block that goes with the one that was removed (its children, the rows of a table).
    pub(super) fn bury(&mut self, id: &str) {
        let now = self.now;
        self.op(
            id,
            &[],
            "update",
            json!({ "alive": false, "last_edited_time": now }),
        );
    }

    /// Attaches `ids`, in order, to the children of `parent`.
    pub(super) fn place(&mut self, parent: &str, ids: &[String], placement: &Placement) {
        let mut previous = match placement {
            Placement::Append { after } => after.clone(),
            Placement::Prepend { .. } => None,
        };
        for id in ids {
            if let Placement::Prepend {
                before: Some(first),
            } = placement
            {
                self.op(
                    parent,
                    &["content"],
                    "listBefore",
                    json!({ "before": first, "id": id }),
                );
                continue;
            }
            let args = match &previous {
                Some(after) => json!({ "after": after, "id": id }),
                None => json!({ "id": id }),
            };
            self.op(parent, &["content"], "listAfter", args);
            previous = Some(id.clone());
        }
    }

    /// The blocks of `nodes` under `parent`, and what is under them. The IDs come from the seed
    /// and the position of each block in the tree, so the same markdown plans the same blocks. The
    /// blocks are not attached to `parent`: that is `place`, which knows where they go.
    pub(super) fn blocks(&mut self, nodes: &[Node], parent: &str, path: &str) -> Vec<Planned> {
        let mut planned = Vec::new();
        for (index, node) in nodes.iter().enumerate() {
            let here = format!("{path}{index}");
            let id = derive_id(&["block", &self.seed, &here]);
            let mut item = match &node.kind {
                Kind::Text(rich) => self.text(&id, parent, "text", rich, None),
                Kind::Header(level, rich) => {
                    let kind = match level {
                        1 => "header",
                        2 => "sub_header",
                        _ => "sub_sub_header",
                    };
                    self.text(&id, parent, kind, rich, None)
                }
                Kind::Bullet(rich) => self.text(&id, parent, "bulleted_list", rich, None),
                Kind::Numbered(rich) => self.text(&id, parent, "numbered_list", rich, None),
                Kind::Quote(rich) => self.text(&id, parent, "quote", rich, None),
                Kind::Todo(rich, checked) => {
                    let mark = json!([[if *checked { "Yes" } else { "No" }]]);
                    self.text(&id, parent, "to_do", rich, Some(("checked", mark)))
                }
                Kind::Code { language, text } => {
                    let code = plain_rich(text);
                    let mark = json!([[language]]);
                    self.text(&id, parent, "code", &code, Some(("language", mark)))
                }
                Kind::Divider => {
                    self.set_block(&id, parent, "divider", None, None);
                    Planned {
                        id: id.clone(),
                        kind: "divider",
                        expect: Expect::Nothing,
                        links: 0,
                        children: Vec::new(),
                    }
                }
                Kind::Table(rows) => self.table(&id, parent, rows),
            };
            let children = self.blocks(&node.children, &id, &format!("{here}."));
            let child_ids: Vec<String> = children.iter().map(|child| child.id.clone()).collect();
            self.place(&id, &child_ids, &Placement::Append { after: None });
            item.children = children;
            planned.push(item);
        }
        planned
    }

    fn text(
        &mut self,
        id: &str,
        parent: &str,
        kind: &'static str,
        rich: &Value,
        extra: Option<(&str, Value)>,
    ) -> Planned {
        let mut properties = Map::new();
        properties.insert("title".into(), rich.clone());
        if let Some((key, value)) = extra {
            properties.insert(key.into(), value);
        }
        self.set_block(id, parent, kind, Some(Value::Object(properties)), None);
        Planned {
            id: id.to_owned(),
            kind,
            expect: Expect::Text(flat(rich)),
            links: count_links(rich),
            children: Vec::new(),
        }
    }

    /// A table block, one `table_row` block per row, the header row first.
    fn table(&mut self, id: &str, parent: &str, rows: &[Vec<Value>]) -> Planned {
        let columns = rows.iter().map(Vec::len).max().unwrap_or(1).max(1);
        let column_ids: Vec<String> = (0..columns).map(|column| column_id(id, column)).collect();
        let format = json!({
            "table_block_column_order": column_ids,
            "table_block_column_header": true,
            "table_block_row_header": false,
            "table_width": columns,
        });
        self.set_block(id, parent, "table", None, Some(format));
        let mut planned_rows = Vec::new();
        for (number, cells) in rows.iter().enumerate() {
            let row_id = derive_id(&["row", id, &number.to_string()]);
            let mut properties = Map::new();
            let (mut words, mut links) = (Vec::new(), 0);
            for (at, column) in column_ids.iter().enumerate() {
                let rich = cells.get(at).cloned().unwrap_or_else(|| json!([]));
                words.push(flat(&rich));
                links += count_links(&rich);
                let empty = rich.as_array().is_some_and(Vec::is_empty);
                properties.insert(column.clone(), if empty { json!([[""]]) } else { rich });
            }
            self.set_block(
                &row_id,
                id,
                "table_row",
                Some(Value::Object(properties)),
                None,
            );
            planned_rows.push(PlannedRow {
                id: row_id,
                cells: words,
                links,
            });
        }
        let row_ids: Vec<String> = planned_rows.iter().map(|row| row.id.clone()).collect();
        self.place(id, &row_ids, &Placement::Append { after: None });
        Planned {
            id: id.to_owned(),
            kind: "table",
            links: planned_rows.iter().map(|row| row.links).sum(),
            expect: Expect::Table {
                columns,
                rows: planned_rows,
            },
            children: Vec::new(),
        }
    }
}
