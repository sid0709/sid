//! A page's blocks, written out as Markdown: nested lists, quotes, code, links, and tables as
//! pipe tables.

use std::collections::BTreeSet;

use serde_json::Value;

use super::{
    args::page_url,
    records::{Records, block_type, content},
    richtext::{Stats, flat, title_of, to_markdown, to_plain},
};

/// The most Markdown a page is rendered to: a ceiling against a runaway, not a size anyone writes to (a page was once cut at 48000
/// characters, and a run that read the first part of it took it for the whole).
pub(super) const MAX_CHARS: usize = 4_000_000;
const MAX_DEPTH: usize = 16;

pub(super) struct Rendered {
    pub markdown: String,
    pub truncated: bool,
}

/// The body of page `root`: its children, as Markdown. Counts what it renders in `stats`.
pub(super) fn render_page(records: &Records, root: &str, stats: &mut Stats) -> Rendered {
    render_page_within(records, root, stats, MAX_CHARS)
}

/// [`render_page`] with the ceiling named, for a test that does not write four million characters.
pub(super) fn render_page_within(
    records: &Records,
    root: &str,
    stats: &mut Stats,
    max_chars: usize,
) -> Rendered {
    let mut renderer = Renderer::new(records, stats, max_chars);
    if let Some(page) = records.alive_block(root) {
        renderer.seen.insert(root.to_owned());
        renderer.walk(&content(page), 0);
    }
    renderer.finish()
}

/// One child of a page and the Markdown it is shown as (what is under it included), as `notion_page` shows it.
pub(super) struct Unit {
    pub id: String,
    pub text: String,
}

/// The children of page `root`, each with its own Markdown: the page as `render_page` shows it, cut at the
/// blocks. A block that shows nothing (an empty paragraph) has an empty text.
pub(super) fn render_units(records: &Records, root: &str) -> Vec<Unit> {
    let mut stats = Stats::default();
    let mut renderer = Renderer::new(records, &mut stats, MAX_CHARS);
    renderer.spans = Some(Vec::new());
    if let Some(page) = records.alive_block(root) {
        renderer.seen.insert(root.to_owned());
        renderer.walk(&content(page), 0);
    }
    renderer.units()
}

struct Renderer<'a> {
    records: &'a Records,
    stats: &'a mut Stats,
    lines: Vec<String>,
    chars: usize,
    max_chars: usize,
    truncated: bool,
    seen: BTreeSet<String>,
    /// The kind of list the last thing written belongs to, so that the next item of that list
    /// follows with no blank line.
    last_list: Option<&'static str>,
    /// When the children of the page are wanted one by one: for each, its ID and the lines it took.
    spans: Option<Vec<(String, usize, usize)>>,
    /// How many blocks are being written inside one another; the children of the page are at none.
    nesting: usize,
}

impl<'a> Renderer<'a> {
    fn new(records: &'a Records, stats: &'a mut Stats, max_chars: usize) -> Self {
        Self {
            records,
            stats,
            lines: Vec::new(),
            chars: 0,
            max_chars,
            truncated: false,
            seen: BTreeSet::new(),
            last_list: None,
            spans: None,
            nesting: 0,
        }
    }

    /// What each child of the page wrote, joined into its text.
    fn units(self) -> Vec<Unit> {
        let lines = &self.lines;
        self.spans
            .iter()
            .flatten()
            .map(|(id, from, to)| Unit {
                id: id.clone(),
                text: lines[*from..*to]
                    .join("\n")
                    .trim_matches('\n')
                    .trim_end()
                    .to_owned(),
            })
            .collect()
    }

    fn finish(self) -> Rendered {
        let joined = self.lines.join("\n");
        let mut markdown = joined.trim_matches('\n').trim_end().to_owned();
        let mut truncated = self.truncated;
        if markdown.chars().count() > self.max_chars {
            markdown = markdown.chars().take(self.max_chars).collect();
            truncated = true;
        }
        Rendered {
            markdown,
            truncated,
        }
    }

    fn push_line(&mut self, line: String) {
        self.chars += line.chars().count() + 1;
        self.lines.push(line);
        if self.chars > self.max_chars {
            self.truncated = true;
        }
    }

    /// Writes a block's lines, a blank line before it unless it continues a list. An item nested
    /// under another follows it whatever the kind of list it is.
    fn put(&mut self, text: &str, list: Option<&'static str>, depth: usize) {
        let after_text = self.lines.last().is_some_and(|line| !line.is_empty());
        let continues =
            list.is_some() && (self.last_list == list || (depth > 0 && self.last_list.is_some()));
        if after_text && !continues {
            self.push_line(String::new());
        }
        for line in text.split('\n') {
            self.push_line(line.to_owned());
        }
        self.last_list = list;
    }

    fn inline(&mut self, rich: &Value) -> String {
        to_markdown(rich, self.records, self.stats)
    }

    fn walk(&mut self, ids: &[&str], depth: usize) {
        let records = self.records;
        let mut number = 0;
        for id in ids {
            if self.truncated {
                return;
            }
            let Some(block) = records.alive_block(id) else {
                continue;
            };
            if depth > MAX_DEPTH || !self.seen.insert((*id).to_owned()) {
                continue;
            }
            self.stats.blocks += 1;
            let kind = block_type(block);
            number = if kind == "numbered_list" {
                number + 1
            } else {
                0
            };
            let from = self.lines.len();
            let top = self.nesting == 0;
            self.nesting += 1;
            self.block(id, block, number, depth);
            self.nesting -= 1;
            if top && let Some(spans) = self.spans.as_mut() {
                spans.push(((*id).to_owned(), from, self.lines.len()));
            }
        }
    }

    fn block(&mut self, id: &str, block: &Value, number: usize, depth: usize) {
        let records = self.records;
        let kind = block_type(block);
        let children = content(block);
        let title = &block["properties"]["title"];
        let pad = "  ".repeat(depth);
        match kind {
            "header" | "sub_header" | "sub_sub_header" | "sub_sub_sub_header" => {
                let hashes = match kind {
                    "header" => "#",
                    "sub_header" => "##",
                    _ => "###",
                };
                let text = self.inline(title);
                self.put(&format!("{hashes} {text}"), None, depth);
                self.walk(&children, depth);
            }
            "bulleted_list" | "numbered_list" | "to_do" | "toggle" => {
                let marker = match kind {
                    "bulleted_list" => "-".to_owned(),
                    "numbered_list" => format!("{number}."),
                    "toggle" => "- ▸".to_owned(),
                    _ if checked(block) => "- [x]".to_owned(),
                    _ => "- [ ]".to_owned(),
                };
                let text = self.inline(title);
                let hang = " ".repeat(marker.chars().count() + 1);
                let text = text.replace('\n', &format!("\n{pad}{hang}"));
                let list = if kind == "numbered_list" {
                    "number"
                } else {
                    "bullet"
                };
                self.put(&format!("{pad}{marker} {text}"), Some(list), depth);
                self.walk(&children, depth + 1);
            }
            "quote" | "callout" => {
                let mut text = self.inline(title);
                if kind == "callout"
                    && let Some(icon) = block["format"]["page_icon"]
                        .as_str()
                        .filter(|icon| !icon.is_empty() && icon.chars().count() <= 4)
                {
                    text = format!("{icon} {text}");
                }
                let quoted: Vec<String> =
                    text.split('\n').map(|line| format!("> {line}")).collect();
                self.put(&quoted.join("\n"), None, depth);
                self.walk(&children, depth);
            }
            "code" => {
                let code = flat(title);
                let fence = if code.contains("```") { "````" } else { "```" };
                let language = to_plain(&block["properties"]["language"], records).to_lowercase();
                let language = if language == "plain text" {
                    String::new()
                } else {
                    language
                };
                self.put(&format!("{fence}{language}\n{code}\n{fence}"), None, depth);
            }
            "divider" => self.put("---", None, depth),
            "equation" => self.put(&format!("$$ {} $$", flat(title)), None, depth),
            "table" => self.table(block, &children, depth),
            "page" => {
                let name = title_of(block, records);
                let name = if name.trim().is_empty() {
                    "Untitled"
                } else {
                    name.trim()
                };
                self.put(&format!("[{name}]({})", page_url(id)), None, depth);
            }
            "collection_view" | "collection_view_page" => {
                let database = block["collection_id"]
                    .as_str()
                    .or_else(|| block["format"]["collection_pointer"]["id"].as_str());
                let name = database
                    .and_then(|database| records.collection(database))
                    .map(|collection| to_plain(&collection["name"], records))
                    .filter(|name| !name.trim().is_empty())
                    .unwrap_or_else(|| title_of(block, records));
                let name = if name.trim().is_empty() {
                    "database"
                } else {
                    name.trim()
                };
                self.put(
                    &format!("[Database: {name}]({})", page_url(id)),
                    None,
                    depth,
                );
            }
            "bookmark" => {
                if let Some(address) = block["properties"]["link"][0][0].as_str() {
                    let name = to_plain(title, records);
                    let name = if name.trim().is_empty() {
                        address
                    } else {
                        name.trim()
                    };
                    self.put(&format!("[{name}]({address})"), None, depth);
                }
            }
            "image" | "video" | "audio" | "file" | "pdf" | "embed" | "figma" | "drive" => {
                if let Some(line) = self.media(block, kind) {
                    self.put(&line, None, depth);
                }
            }
            "alias" | "link_to_page" => {
                if let Some(target) = block["format"]["alias_pointer"]["id"].as_str() {
                    let name = records
                        .block(target)
                        .map(|page| title_of(page, records))
                        .filter(|name| !name.trim().is_empty())
                        .unwrap_or_else(|| "page".into());
                    self.put(
                        &format!("[{}]({})", name.trim(), page_url(target)),
                        None,
                        depth,
                    );
                }
            }
            "table_of_contents" | "breadcrumb" | "table_row" => {}
            "column_list"
            | "column"
            | "synced_container"
            | "transclusion_container"
            | "transclusion_reference" => self.walk(&children, depth),
            _ => {
                let text = self.inline(title);
                if !text.trim().is_empty() {
                    self.put(&text, None, depth);
                }
                self.walk(&children, depth);
            }
        }
    }

    fn media(&mut self, block: &Value, kind: &str) -> Option<String> {
        let source = block["properties"]["source"][0][0]
            .as_str()
            .or_else(|| block["format"]["display_source"].as_str())?;
        let caption = to_plain(&block["properties"]["caption"], self.records);
        Some(if kind == "image" {
            format!("![{caption}]({source})")
        } else {
            let label = if caption.trim().is_empty() {
                kind
            } else {
                caption.trim()
            };
            format!("[{label}]({source})")
        })
    }

    /// A table block: its rows are its children, its columns `table_block_column_order`.
    fn table(&mut self, block: &Value, children: &[&str], depth: usize) {
        let records = self.records;
        let rows: Vec<(&str, &Value)> = children
            .iter()
            .filter_map(|id| Some((*id, records.alive_block(id)?)))
            .filter(|(_, row)| block_type(row) == "table_row")
            .collect();
        let Some((_, first)) = rows.first() else {
            return;
        };
        let mut columns: Vec<String> = block["format"]["table_block_column_order"]
            .as_array()
            .map(|order| {
                order
                    .iter()
                    .filter_map(Value::as_str)
                    .map(str::to_owned)
                    .collect()
            })
            .unwrap_or_default();
        if columns.is_empty() {
            columns = first["properties"]
                .as_object()
                .map(|cells| cells.keys().cloned().collect())
                .unwrap_or_default();
            columns.sort();
        }
        let mut grid: Vec<Vec<String>> = Vec::new();
        for (id, row) in &rows {
            self.seen.insert((*id).to_owned());
            self.stats.blocks += 1;
            let cells = columns
                .iter()
                .map(|column| {
                    self.inline(&row["properties"][column.as_str()])
                        .replace('|', "\\|")
                        .replace('\n', "<br>")
                })
                .collect();
            grid.push(cells);
        }
        self.stats.tables += 1;
        let width = columns.len().max(1);
        let header = block["format"]["table_block_column_header"]
            .as_bool()
            .unwrap_or(false);
        let (head, body) = if header {
            (grid[0].clone(), &grid[1..])
        } else {
            (vec![String::new(); width], &grid[..])
        };
        let line = |cells: &[String]| format!("| {} |", cells.join(" | "));
        let mut text = vec![line(&head), format!("|{}", " --- |".repeat(width))];
        text.extend(body.iter().map(|cells| line(cells)));
        self.put(&text.join("\n"), None, depth);
    }
}

fn checked(block: &Value) -> bool {
    block["properties"]["checked"][0][0].as_str() == Some("Yes")
}
