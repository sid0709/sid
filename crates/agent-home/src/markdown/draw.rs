//! An answer's blocks drawn: paragraphs, headings, lists with their markers, quotes, code, rules and tables, in the
//! view's own colours and sizes. The words of each block are drawn by the view (`draw`'s `words`), in the order they
//! are read, so that a selection running over several follows them; the links in them open (`links.rs`).

use std::ops::Range;

use gpui::{
    AnyElement, Div, FontStyle, FontWeight, HighlightStyle, Hsla, SharedString, StrikethroughStyle,
    StyledText, UnderlineStyle, div, prelude::*, px,
};

use super::{Block, Inline, Links, Marker, Open, Span};
use crate::named::Named as _;

/// Code is set in the platform's own fixed-width face.
const CODE_FONT: &str = if cfg!(target_os = "macos") {
    "Menlo"
} else if cfg!(target_os = "windows") {
    "Consolas"
} else {
    "DejaVu Sans Mono"
};

/// The colours and sizes an answer is drawn in: the view's own.
#[derive(Clone, Copy, Debug)]
pub struct Look {
    /// What is quieter than the words: a list's markers, a quote.
    pub muted: Hsla,
    pub link: Hsla,
    /// The ground under code, and under a table's head.
    pub code: Hsla,
    /// A rule, a quote's bar, a table's lines.
    pub rule: Hsla,
    /// The size of the words, and the height of a line of them.
    pub size: f32,
    pub line: f32,
}

/// How each span of `words` is set apart, in the order the spans were read; they may overlap.
pub fn styles(words: &Inline, look: &Look) -> Vec<(Range<usize>, HighlightStyle)> {
    words
        .spans
        .iter()
        .map(|(range, span)| {
            let style = match span {
                Span::Strong => HighlightStyle {
                    font_weight: Some(FontWeight::SEMIBOLD),
                    ..Default::default()
                },
                Span::Emphasis => HighlightStyle {
                    font_style: Some(FontStyle::Italic),
                    ..Default::default()
                },
                Span::Strike => HighlightStyle {
                    strikethrough: Some(StrikethroughStyle {
                        thickness: px(1.),
                        color: None,
                    }),
                    ..Default::default()
                },
                Span::Code => HighlightStyle {
                    background_color: Some(look.code),
                    ..Default::default()
                },
                Span::Link(_) => HighlightStyle {
                    color: Some(look.link),
                    underline: Some(UnderlineStyle {
                        thickness: px(1.),
                        color: None,
                        wavy: false,
                    }),
                    ..Default::default()
                },
            };
            (range.clone(), style)
        })
        .collect()
}

/// Styles laid one over another, each over those before it, as runs that follow one another without overlapping:
/// what gpui's `StyledText::with_highlights` takes.
pub fn layered(styles: Vec<(Range<usize>, HighlightStyle)>) -> Vec<(Range<usize>, HighlightStyle)> {
    let mut edges: Vec<usize> = styles
        .iter()
        .flat_map(|(range, _)| [range.start, range.end])
        .collect();
    edges.sort_unstable();
    edges.dedup();
    let mut runs: Vec<(Range<usize>, HighlightStyle)> = Vec::new();
    for pair in edges.windows(2) {
        let (from, to) = (pair[0], pair[1]);
        let style = styles
            .iter()
            .filter(|(range, _)| range.start <= from && to <= range.end)
            .map(|(_, style)| *style)
            .reduce(|under, over| under.highlight(over));
        let Some(style) = style else {
            continue;
        };
        match runs.last_mut() {
            Some((last, same)) if last.end == from && *same == style => last.end = to,
            _ => runs.push((from..to, style)),
        }
    }
    runs
}

/// The words of a block as a view draws them: the text, how its spans are set apart, and where its links are.
pub struct Piece {
    pub text: SharedString,
    pub styles: Vec<(Range<usize>, HighlightStyle)>,
    pub links: Vec<(Range<usize>, String)>,
}

impl Piece {
    fn of(words: &Inline, look: &Look) -> Self {
        let links = words
            .spans
            .iter()
            .filter_map(|(range, span)| match span {
                Span::Link(address) => Some((range.clone(), address.clone())),
                _ => None,
            })
            .collect();
        Self {
            text: SharedString::from(words.text.clone()),
            styles: styles(words, look),
            links,
        }
    }
}

/// Words drawn as they are, with their spans set apart, and not to be selected; a click on a link opens it.
pub fn plain(piece: Piece, links: &Links, open: &Open) -> AnyElement {
    let words = StyledText::new(piece.text.clone()).with_highlights(layered(piece.styles));
    if piece.links.is_empty() {
        return words.into_any_element();
    }
    let layout = words.layout().clone();
    let first = piece.links[0].1.clone();
    div()
        .named(move || format!("fa-link-{first}"))
        .relative()
        .child(words)
        .child(links.over(layout, piece.text, piece.links, open.clone()))
        .into_any_element()
}

/// The blocks, top to bottom. `words` draws the words of each.
pub fn draw(blocks: &[Block], look: &Look, words: &mut dyn FnMut(Piece) -> AnyElement) -> Div {
    let mut text = |styled: &Inline| words(Piece::of(styled, look));
    let mut column = div()
        .flex()
        .flex_col()
        .text_size(px(look.size))
        .line_height(px(look.line));
    let mut before: Option<&Block> = None;
    for block in blocks {
        let gap = match (before, block) {
            (None, _) => 0.,
            (Some(Block::Item { .. }), Block::Item { .. }) => look.line * 0.2,
            _ => look.line * 0.5,
        };
        let drawn = match block {
            Block::Paragraph(styled) => div().child(text(styled)),
            Block::Heading(level, styled) => {
                let scale = match level {
                    1 => 1.3,
                    2 => 1.18,
                    3 => 1.08,
                    _ => 1.0,
                };
                div()
                    .text_size(px(look.size * scale))
                    .line_height(px(look.line * scale))
                    .font_weight(FontWeight::SEMIBOLD)
                    .child(text(styled))
            }
            Block::Item {
                depth,
                marker,
                words: styled,
            } => {
                let mark = match marker {
                    Some(Marker::Bullet) if depth % 2 == 0 => "•".to_owned(),
                    Some(Marker::Bullet) => "◦".to_owned(),
                    Some(Marker::Number(number)) => format!("{number}."),
                    None => String::new(),
                };
                div()
                    .flex()
                    .pl(px(*depth as f32 * look.size * 1.3))
                    .child(
                        div()
                            .flex_none()
                            .w(px(look.size * 1.6))
                            .text_color(look.muted)
                            .child(mark),
                    )
                    .child(div().flex_1().min_w_0().child(text(styled)))
            }
            Block::Quote(styled) => div()
                .border_l_2()
                .border_color(look.rule)
                .pl(px(10.))
                .text_color(look.muted)
                .child(text(styled)),
            Block::Code(code) => div()
                .rounded(px(6.))
                .bg(look.code)
                .px(px(10.))
                .py(px(8.))
                .font_family(CODE_FONT)
                .text_size(px(look.size * 0.9))
                .line_height(px(look.line * 0.9))
                .child(text(&Inline {
                    text: code.clone(),
                    spans: Vec::new(),
                })),
            Block::Rule => div().h(px(1.)).bg(look.rule),
            Block::Table { head, rows } => {
                let columns = rows.iter().map(Vec::len).fold(head.len(), usize::max);
                let mut table = div()
                    .flex()
                    .flex_col()
                    .border_1()
                    .border_color(look.rule)
                    .rounded(px(6.))
                    .overflow_hidden();
                let lines = std::iter::once((true, head))
                    .filter(|(_, cells)| !cells.is_empty())
                    .chain(rows.iter().map(|row| (false, row)));
                for (at, (header, cells)) in lines.enumerate() {
                    let mut line = div()
                        .flex()
                        .when(at > 0, |line| line.border_t_1().border_color(look.rule))
                        .when(header, |line| {
                            line.bg(look.code).font_weight(FontWeight::SEMIBOLD)
                        });
                    for column in 0..columns {
                        let cell = cells.get(column).map(&mut text);
                        line = line.child(
                            div()
                                .flex_1()
                                .min_w_0()
                                .px(px(8.))
                                .py(px(4.))
                                .children(cell),
                        );
                    }
                    table = table.child(line);
                }
                table
            }
        };
        column = column.child(drawn.mt(px(gap)));
        before = Some(block);
    }
    column
}
