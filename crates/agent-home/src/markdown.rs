//! Markdown, as Sid's answers are written: read with pulldown-cmark into blocks of words, each with the spans that are
//! strong, emphasised, struck through, code or a link, for a view to draw (`draw`). The Agent panel and Full Agent
//! draw an answer with the same blocks; what holds the words (selectable in the panel, plain in Full Agent) is each
//! view's own.
//!
//! A line break inside a paragraph stays a line break: an answer is written for the eye, not wrapped by hand, so a
//! break in it is meant.

mod draw;
mod links;

pub use draw::{Look, Piece, draw, layered, plain, styles};
pub use links::{Links, Open, openable};

use std::ops::Range;

use pulldown_cmark::{Event, HeadingLevel, Options, Parser, Tag, TagEnd};

/// How a part of some words is set apart.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Span {
    Strong,
    Emphasis,
    Strike,
    Code,
    Link(String),
}

/// Words with the parts of them that are set apart, by their place in the text.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Inline {
    pub text: String,
    pub spans: Vec<(Range<usize>, Span)>,
}

/// What a list item begins with.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Marker {
    Bullet,
    Number(u64),
}

/// A block of an answer, top to bottom.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Block {
    Paragraph(Inline),
    /// A heading, 1 the largest.
    Heading(u8, Inline),
    /// A list's item at `depth`, 0 the outermost: its marker, or none for a later paragraph of the same item.
    Item {
        depth: usize,
        marker: Option<Marker>,
        words: Inline,
    },
    Quote(Inline),
    Code(String),
    Rule,
    Table {
        head: Vec<Inline>,
        rows: Vec<Vec<Inline>>,
    },
}

/// The blocks of `text`.
pub fn parse(text: &str) -> Vec<Block> {
    let options =
        Options::ENABLE_TABLES | Options::ENABLE_STRIKETHROUGH | Options::ENABLE_TASKLISTS;
    let mut reader = Reader::default();
    for event in Parser::new_ext(text, options) {
        reader.read(event);
    }
    reader.flush();
    reader.blocks
}

#[derive(Default)]
struct Table {
    head: Vec<Inline>,
    rows: Vec<Vec<Inline>>,
    row: Vec<Inline>,
}

#[derive(Default)]
struct Reader {
    blocks: Vec<Block>,
    /// The words being read, not yet a block.
    words: Option<Inline>,
    /// The spans begun and not yet ended: where each began.
    open: Vec<(usize, Span)>,
    heading: Option<u8>,
    quotes: usize,
    /// The lists the words are in, the innermost last: the number of the next item of a numbered one.
    lists: Vec<Option<u64>>,
    /// The marker of the item begun, for its first words.
    marker: Option<Marker>,
    code: Option<String>,
    table: Option<Table>,
}

impl Reader {
    fn words(&mut self) -> &mut Inline {
        self.words.get_or_insert_with(Inline::default)
    }

    fn push(&mut self, text: &str) {
        if let Some(code) = &mut self.code {
            code.push_str(text);
        } else {
            self.words().text.push_str(text);
        }
    }

    /// The words read so far become a block, of the kind of where they are.
    fn flush(&mut self) {
        let Some(mut words) = self.words.take() else {
            return;
        };
        let kept = words.text.trim_end().len();
        words.text.truncate(kept);
        words.spans.retain_mut(|(range, _)| {
            range.end = range.end.min(kept);
            range.start < range.end
        });
        if words.text.is_empty() && self.marker.is_none() {
            return;
        }
        let block = if let Some(level) = self.heading {
            Block::Heading(level, words)
        } else if !self.lists.is_empty() {
            Block::Item {
                depth: self.lists.len() - 1,
                marker: self.marker.take(),
                words,
            }
        } else if self.quotes > 0 {
            Block::Quote(words)
        } else {
            Block::Paragraph(words)
        };
        self.blocks.push(block);
    }

    fn begin(&mut self, span: Span) {
        let at = self.words().text.len();
        self.open.push((at, span));
    }

    fn end(&mut self) {
        let Some((start, span)) = self.open.pop() else {
            return;
        };
        let words = self.words();
        if start < words.text.len() {
            words.spans.push((start..words.text.len(), span));
        }
    }

    fn read(&mut self, event: Event) {
        match event {
            Event::Start(tag) => self.start(tag),
            Event::End(tag) => self.close(tag),
            Event::Text(text) | Event::Html(text) | Event::InlineHtml(text) => self.push(&text),
            Event::InlineMath(text) | Event::DisplayMath(text) => self.push(&text),
            Event::Code(text) => {
                self.begin(Span::Code);
                self.push(&text);
                self.end();
            }
            Event::SoftBreak | Event::HardBreak => self.push("\n"),
            Event::Rule => {
                self.flush();
                self.blocks.push(Block::Rule);
            }
            Event::TaskListMarker(done) => self.push(if done { "☑ " } else { "☐ " }),
            Event::FootnoteReference(name) => self.push(&format!("[{name}]")),
        }
    }

    fn start(&mut self, tag: Tag) {
        match tag {
            Tag::Paragraph | Tag::HtmlBlock => self.flush(),
            Tag::Heading { level, .. } => {
                self.flush();
                self.heading = Some(match level {
                    HeadingLevel::H1 => 1,
                    HeadingLevel::H2 => 2,
                    HeadingLevel::H3 => 3,
                    _ => 4,
                });
            }
            Tag::BlockQuote(_) => {
                self.flush();
                self.quotes += 1;
            }
            Tag::CodeBlock(_) => {
                self.flush();
                self.code = Some(String::new());
            }
            Tag::List(first) => {
                self.flush();
                self.lists.push(first);
            }
            Tag::Item => {
                self.flush();
                self.marker = Some(match self.lists.last_mut() {
                    Some(Some(number)) => {
                        *number += 1;
                        Marker::Number(*number - 1)
                    }
                    _ => Marker::Bullet,
                });
            }
            Tag::Table(_) => {
                self.flush();
                self.table = Some(Table::default());
            }
            Tag::TableHead | Tag::TableRow => {
                if let Some(table) = &mut self.table {
                    table.row.clear();
                }
            }
            Tag::TableCell => self.words = Some(Inline::default()),
            Tag::Emphasis => self.begin(Span::Emphasis),
            Tag::Strong => self.begin(Span::Strong),
            Tag::Strikethrough => self.begin(Span::Strike),
            Tag::Link { dest_url, .. } => self.begin(Span::Link(dest_url.into_string())),
            _ => {}
        }
    }

    fn close(&mut self, tag: TagEnd) {
        match tag {
            TagEnd::Paragraph | TagEnd::HtmlBlock | TagEnd::Item => self.flush(),
            TagEnd::Heading(_) => {
                self.flush();
                self.heading = None;
            }
            TagEnd::BlockQuote(_) => {
                self.flush();
                self.quotes = self.quotes.saturating_sub(1);
            }
            TagEnd::CodeBlock => {
                if let Some(code) = self.code.take() {
                    self.blocks
                        .push(Block::Code(code.trim_end_matches('\n').to_owned()));
                }
            }
            TagEnd::List(_) => {
                self.flush();
                self.lists.pop();
            }
            TagEnd::TableCell => {
                let cell = self.words.take().unwrap_or_default();
                if let Some(table) = &mut self.table {
                    table.row.push(cell);
                }
            }
            TagEnd::TableHead => {
                if let Some(table) = &mut self.table {
                    table.head = std::mem::take(&mut table.row);
                }
            }
            TagEnd::TableRow => {
                if let Some(table) = &mut self.table {
                    let row = std::mem::take(&mut table.row);
                    table.rows.push(row);
                }
            }
            TagEnd::Table => {
                if let Some(table) = self.table.take() {
                    self.blocks.push(Block::Table {
                        head: table.head,
                        rows: table.rows,
                    });
                }
            }
            TagEnd::Emphasis | TagEnd::Strong | TagEnd::Strikethrough | TagEnd::Link => self.end(),
            _ => {}
        }
    }
}

#[cfg(test)]
mod tests;
