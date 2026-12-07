//! Markdown, read into the blocks Notion keeps: headings, paragraphs, lists (nested), to-dos,
//! quotes, code, dividers and tables.

use serde_json::Value;

use super::{inline::to_rich, richtext::count_links};

/// What a call may write at once.
pub(super) const MAX_BLOCKS: usize = 500;

pub(super) enum Kind {
    Text(Value),
    /// Level 1 to 3.
    Header(u8, Value),
    Bullet(Value),
    Numbered(Value),
    Todo(Value, bool),
    Quote(Value),
    Code {
        language: String,
        text: String,
    },
    Divider,
    /// The rows of cells, header row first.
    Table(Vec<Vec<Value>>),
}

pub(super) struct Node {
    pub kind: Kind,
    pub children: Vec<Node>,
}

/// How many blocks a tree is, the rows of its tables included.
pub(super) fn block_count(nodes: &[Node]) -> usize {
    nodes
        .iter()
        .map(|node| {
            let rows = match &node.kind {
                Kind::Table(rows) => rows.len(),
                _ => 0,
            };
            1 + rows + block_count(&node.children)
        })
        .sum()
}

/// The links a tree asks for.
pub(super) fn wanted_links(nodes: &[Node]) -> usize {
    nodes
        .iter()
        .map(|node| {
            let own = match &node.kind {
                Kind::Text(rich)
                | Kind::Header(_, rich)
                | Kind::Bullet(rich)
                | Kind::Numbered(rich)
                | Kind::Todo(rich, _)
                | Kind::Quote(rich) => count_links(rich),
                Kind::Table(rows) => rows.iter().flatten().map(count_links).sum(),
                Kind::Code { .. } | Kind::Divider => 0,
            };
            own + wanted_links(&node.children)
        })
        .sum()
}

/// How many tables a tree asks for.
pub(super) fn wanted_tables(nodes: &[Node]) -> usize {
    nodes
        .iter()
        .map(|node| {
            usize::from(matches!(node.kind, Kind::Table(_))) + wanted_tables(&node.children)
        })
        .sum()
}

#[derive(Clone, Copy, PartialEq)]
enum ListKind {
    Bullet,
    Numbered,
    Todo(bool),
}

/// A list item that may still take children and lines.
struct Open {
    indent: usize,
    kind: ListKind,
    raw: String,
    children: Vec<Node>,
}

pub(super) fn parse_markdown(markdown: &str) -> Result<Vec<Node>, String> {
    let text = markdown.replace("\r\n", "\n").replace('\r', "\n");
    let lines: Vec<&str> = text.split('\n').collect();
    let mut out = Vec::new();
    let mut list: Vec<Open> = Vec::new();
    let mut at = 0;
    while at < lines.len() {
        let line = lines[at];
        let trimmed = line.trim();
        if trimmed.is_empty() {
            if !list.is_empty() && !list_goes_on(&lines, at) {
                close_list(&mut list, &mut out);
            }
            while lines.get(at).is_some_and(|blank| blank.trim().is_empty()) {
                at += 1;
            }
            continue;
        }
        if !is_divider(trimmed)
            && let Some((indent, kind, item)) = list_item(line)
        {
            open_item(
                &mut list,
                &mut out,
                Open {
                    indent,
                    kind,
                    raw: item.to_owned(),
                    children: Vec::new(),
                },
            );
            at += 1;
            continue;
        }
        if let Some(open) = list.last_mut()
            && indent_of(line) > open.indent
            && !starts_block(&lines, at)
        {
            open.raw.push('\n');
            open.raw.push_str(trimmed);
            at += 1;
            continue;
        }
        close_list(&mut list, &mut out);
        at = block(&lines, at, &mut out);
    }
    close_list(&mut list, &mut out);
    if block_count(&out) > MAX_BLOCKS {
        return Err(format!(
            "The markdown makes more than {MAX_BLOCKS} blocks. Write it in several calls."
        ));
    }
    Ok(out)
}

/// Parses the block that starts at line `at`; returns the line after it.
fn block(lines: &[&str], at: usize, out: &mut Vec<Node>) -> usize {
    let trimmed = lines[at].trim();
    let plain = |kind| Node {
        kind,
        children: Vec::new(),
    };
    if let Some(fence) = fence_of(trimmed) {
        let info = trimmed[fence.len()..].trim();
        let mut code = Vec::new();
        let mut next = at + 1;
        while next < lines.len() {
            let closing = lines[next].trim();
            if closing.starts_with(fence) && closing.chars().all(|c| fence.starts_with(c)) {
                next += 1;
                break;
            }
            code.push(lines[next]);
            next += 1;
        }
        let language = notion_language(info.split_whitespace().next().unwrap_or(""));
        out.push(plain(Kind::Code {
            language,
            text: code.join("\n"),
        }));
        return next;
    }
    if is_divider(trimmed) {
        out.push(plain(Kind::Divider));
        return at + 1;
    }
    if let Some((level, title)) = heading(trimmed) {
        out.push(plain(Kind::Header(level, to_rich(title))));
        return at + 1;
    }
    if let Some((rows, next)) = table(lines, at) {
        out.push(plain(Kind::Table(rows)));
        return next;
    }
    if trimmed.starts_with('>') {
        let mut quoted = Vec::new();
        let mut next = at;
        while next < lines.len() && lines[next].trim_start().starts_with('>') {
            let body = lines[next].trim_start()[1..].trim_start_matches(' ');
            quoted.push(body.trim_end());
            next += 1;
        }
        out.push(plain(Kind::Quote(to_rich(quoted.join("\n").trim()))));
        return next;
    }
    let mut paragraph = vec![trimmed];
    let mut next = at + 1;
    while next < lines.len() && !lines[next].trim().is_empty() && !starts_block(lines, next) {
        paragraph.push(lines[next].trim());
        next += 1;
    }
    out.push(plain(Kind::Text(to_rich(&paragraph.join("\n")))));
    next
}

/// Whether line `at` begins a block other than a paragraph.
fn starts_block(lines: &[&str], at: usize) -> bool {
    let trimmed = lines[at].trim();
    fence_of(trimmed).is_some()
        || is_divider(trimmed)
        || heading(trimmed).is_some()
        || trimmed.starts_with('>')
        || list_item(lines[at]).is_some()
        || table(lines, at).is_some()
}

fn indent_of(line: &str) -> usize {
    line.chars()
        .take_while(|c| *c == ' ' || *c == '\t')
        .map(|c| if c == '\t' { 4 } else { 1 })
        .sum()
}

/// Whether the list goes on after the blank line at `at`: another item follows.
fn list_goes_on(lines: &[&str], at: usize) -> bool {
    lines[at..]
        .iter()
        .find(|line| !line.trim().is_empty())
        .is_some_and(|line| list_item(line).is_some() && !is_divider(line.trim()))
}

fn list_item(line: &str) -> Option<(usize, ListKind, &str)> {
    let rest = line.trim_start();
    let indent = indent_of(line);
    let after_marker = |marker: &str| {
        rest.strip_prefix(marker)
            .filter(|tail| tail.is_empty() || tail.starts_with(' '))
    };
    for marker in ["-", "*", "+"] {
        if let Some(tail) = after_marker(marker) {
            let item = tail.trim_start();
            for (prefix, checked) in [("[ ]", false), ("[x]", true), ("[X]", true)] {
                if let Some(todo) = item
                    .strip_prefix(prefix)
                    .filter(|t| t.is_empty() || t.starts_with(' '))
                {
                    return Some((indent, ListKind::Todo(checked), todo.trim_start()));
                }
            }
            return Some((indent, ListKind::Bullet, item));
        }
    }
    let digits = rest.bytes().take_while(u8::is_ascii_digit).count();
    if (1..=9).contains(&digits)
        && matches!(rest.as_bytes().get(digits), Some(b'.' | b')'))
        && rest[digits + 1..].starts_with(' ')
    {
        return Some((indent, ListKind::Numbered, rest[digits + 1..].trim_start()));
    }
    None
}

/// Adds an item to the open list: an item indented deeper than the last is its child.
fn open_item(list: &mut Vec<Open>, out: &mut Vec<Node>, item: Open) {
    while list.last().is_some_and(|open| open.indent >= item.indent) {
        finish_last(list, out);
    }
    list.push(item);
}

fn finish_last(list: &mut Vec<Open>, out: &mut Vec<Node>) {
    let Some(open) = list.pop() else { return };
    let rich = to_rich(open.raw.trim());
    let kind = match open.kind {
        ListKind::Bullet => Kind::Bullet(rich),
        ListKind::Numbered => Kind::Numbered(rich),
        ListKind::Todo(checked) => Kind::Todo(rich, checked),
    };
    let node = Node {
        kind,
        children: open.children,
    };
    match list.last_mut() {
        Some(parent) => parent.children.push(node),
        None => out.push(node),
    }
}

fn close_list(list: &mut Vec<Open>, out: &mut Vec<Node>) {
    while !list.is_empty() {
        finish_last(list, out);
    }
}

/// The run of backticks or tildes that opens a code fence.
fn fence_of(trimmed: &str) -> Option<&str> {
    let first = trimmed.chars().next().filter(|c| *c == '`' || *c == '~')?;
    let run = trimmed.chars().take_while(|c| *c == first).count();
    (run >= 3).then(|| &trimmed[..run])
}

/// Three or more of one of `-`, `*`, `_`, with nothing else but spaces.
fn is_divider(trimmed: &str) -> bool {
    let mut marks = trimmed.chars().filter(|c| !c.is_whitespace());
    let Some(first) = marks.next().filter(|c| matches!(c, '-' | '*' | '_')) else {
        return false;
    };
    let rest: Vec<char> = marks.collect();
    rest.len() >= 2 && rest.iter().all(|c| *c == first)
}

fn heading(trimmed: &str) -> Option<(u8, &str)> {
    let hashes = trimmed.chars().take_while(|c| *c == '#').count();
    if !(1..=6).contains(&hashes) || !trimmed[hashes..].starts_with(' ') {
        return None;
    }
    let title = trimmed[hashes..].trim().trim_end_matches('#').trim_end();
    (!title.is_empty()).then_some((u8::try_from(hashes.min(3)).unwrap_or(3), title))
}

/// A pipe table starting at line `at`: a header row, a separator row, then rows. Returns the
/// rows of cells (header first, all as wide as the widest) and the line after the table.
fn table(lines: &[&str], at: usize) -> Option<(Vec<Vec<Value>>, usize)> {
    let header = lines[at].trim();
    let separator = lines.get(at + 1)?.trim();
    if !header.contains('|') || !is_separator(separator) {
        return None;
    }
    let mut rows = vec![split_row(header)];
    let mut next = at + 2;
    while next < lines.len() && lines[next].trim().contains('|') {
        rows.push(split_row(lines[next].trim()));
        next += 1;
    }
    let width = rows.iter().map(Vec::len).max().unwrap_or(1).max(1);
    let rows = rows
        .into_iter()
        .map(|mut row| {
            row.resize(width, String::new());
            row.iter().map(|cell| to_rich(cell)).collect()
        })
        .collect();
    Some((rows, next))
}

fn is_separator(line: &str) -> bool {
    line.contains('-')
        && line.contains('|')
        && split_row(line).iter().all(|cell| {
            let cell = cell.trim();
            !cell.is_empty()
                && cell.trim_matches(':').chars().all(|c| c == '-')
                && cell.contains('-')
        })
}

/// The cells of a table row: split at pipes that are not escaped, `\|` read as `|`.
fn split_row(line: &str) -> Vec<String> {
    let line = line.trim();
    let line = line.strip_prefix('|').unwrap_or(line);
    let line = if line.ends_with('|') && !line.ends_with("\\|") {
        &line[..line.len() - 1]
    } else {
        line
    };
    let mut cells = Vec::new();
    let mut current = String::new();
    let mut characters = line.chars().peekable();
    while let Some(character) = characters.next() {
        match character {
            '\\' if characters.peek() == Some(&'|') => {
                characters.next();
                current.push('|');
            }
            '|' => cells.push(std::mem::take(&mut current)),
            other => current.push(other),
        }
    }
    cells.push(current);
    cells
        .into_iter()
        .map(|cell| cell.trim().to_owned())
        .collect()
}

/// The name Notion gives a code block's language.
fn notion_language(info: &str) -> String {
    let known = [
        ("js", "JavaScript"),
        ("javascript", "JavaScript"),
        ("ts", "TypeScript"),
        ("typescript", "TypeScript"),
        ("py", "Python"),
        ("python", "Python"),
        ("rust", "Rust"),
        ("rs", "Rust"),
        ("json", "JSON"),
        ("bash", "Bash"),
        ("sh", "Shell"),
        ("shell", "Shell"),
        ("zsh", "Shell"),
        ("html", "HTML"),
        ("css", "CSS"),
        ("sql", "SQL"),
        ("yaml", "YAML"),
        ("yml", "YAML"),
        ("toml", "TOML"),
        ("go", "Go"),
        ("java", "Java"),
        ("c", "C"),
        ("cpp", "C++"),
        ("md", "Markdown"),
        ("markdown", "Markdown"),
        ("swift", "Swift"),
        ("kotlin", "Kotlin"),
        ("ruby", "Ruby"),
        ("diff", "Diff"),
        ("xml", "XML"),
    ];
    let lowered = info.to_ascii_lowercase();
    known
        .iter()
        .find(|(name, _)| *name == lowered)
        .map_or("Plain Text", |(_, notion)| *notion)
        .to_owned()
}
