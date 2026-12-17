use gpui::{FontWeight, HighlightStyle, hsla};

use super::*;

/// The words of each span of `words` of the given kind.
fn spanned<'a>(words: &'a Inline, kind: &Span) -> Vec<&'a str> {
    words
        .spans
        .iter()
        .filter(|(_, span)| span == kind)
        .map(|(range, _)| &words.text[range.clone()])
        .collect()
}

fn words(block: &Block) -> &Inline {
    match block {
        Block::Paragraph(words) | Block::Heading(_, words) | Block::Quote(words) => words,
        Block::Item { words, .. } => words,
        other => panic!("{other:?} has no words of its own"),
    }
}

#[test]
fn an_answer_with_a_list_of_finds_loses_its_marks_and_keeps_what_they_meant() {
    let answer = "Amazon에서 검색해 확인한 결과, 5개를 찾았습니다.\n\n\
        - AULA F75 Pro (2.4GHz/USB-C/BT5.0): **$68.99**, 평점 **4.6** (1,989개 평가)\n\
        - Kisnt KN85: **$48.99**, 평점 **4.5** (1,405개 평가)\n\n\
        가격과 평점은 검색 결과 목록에 표시된 값입니다.";
    let blocks = parse(answer);
    assert_eq!(blocks.len(), 4, "{blocks:#?}");
    assert!(matches!(&blocks[0], Block::Paragraph(words) if words.text.ends_with("찾았습니다.")));
    let Block::Item {
        depth: 0,
        marker: Some(Marker::Bullet),
        words: first,
    } = &blocks[1]
    else {
        panic!("{:?} is the first find", blocks[1]);
    };
    assert_eq!(
        first.text,
        "AULA F75 Pro (2.4GHz/USB-C/BT5.0): $68.99, 평점 4.6 (1,989개 평가)"
    );
    assert_eq!(spanned(first, &Span::Strong), ["$68.99", "4.6"]);
    assert!(matches!(
        &blocks[2],
        Block::Item {
            marker: Some(Marker::Bullet),
            ..
        }
    ));
    assert_eq!(spanned(words(&blocks[2]), &Span::Strong), ["$48.99", "4.5"]);
    assert!(matches!(&blocks[3], Block::Paragraph(words) if !words.text.contains('*')));
}

#[test]
fn headings_numbers_nested_lists_quotes_code_rules_and_tables_are_blocks_of_their_own() {
    let answer = "# Plan\n\n\
        1. First\n\
        2. Second\n   - inner\n\n\
        > Quoted *softly*\n\n\
        ```rust\nfn main() {}\n```\n\n\
        ---\n\n\
        | Name | Price |\n| --- | --- |\n| A | **$1** |\n";
    let blocks = parse(answer);
    assert!(matches!(&blocks[0], Block::Heading(1, words) if words.text == "Plan"));
    assert!(
        matches!(&blocks[1], Block::Item { depth: 0, marker: Some(Marker::Number(1)), words } if words.text == "First")
    );
    assert!(
        matches!(&blocks[2], Block::Item { depth: 0, marker: Some(Marker::Number(2)), words } if words.text == "Second")
    );
    assert!(
        matches!(&blocks[3], Block::Item { depth: 1, marker: Some(Marker::Bullet), words } if words.text == "inner")
    );
    let Block::Quote(quote) = &blocks[4] else {
        panic!("{:?} is the quote", blocks[4]);
    };
    assert_eq!(spanned(quote, &Span::Emphasis), ["softly"]);
    assert_eq!(blocks[5], Block::Code("fn main() {}".into()));
    assert_eq!(blocks[6], Block::Rule);
    let Block::Table { head, rows } = &blocks[7] else {
        panic!("{:?} is the table", blocks[7]);
    };
    let head: Vec<&str> = head.iter().map(|cell| cell.text.as_str()).collect();
    assert_eq!(head, ["Name", "Price"]);
    assert_eq!(rows.len(), 1);
    assert_eq!(rows[0][0].text, "A");
    assert_eq!(spanned(&rows[0][1], &Span::Strong), ["$1"]);
    assert_eq!(blocks.len(), 8);
}

#[test]
fn links_code_and_struck_words_are_spans_and_a_line_break_stays() {
    let blocks =
        parse("See [the page](https://example.com) and `cargo test`,\n~~not this~~ ***both***");
    let [Block::Paragraph(words)] = blocks.as_slice() else {
        panic!("{blocks:?} is one paragraph");
    };
    assert_eq!(words.text, "See the page and cargo test,\nnot this both");
    assert_eq!(
        spanned(words, &Span::Link("https://example.com".into())),
        ["the page"]
    );
    assert_eq!(spanned(words, &Span::Code), ["cargo test"]);
    assert_eq!(spanned(words, &Span::Strike), ["not this"]);
    assert_eq!(spanned(words, &Span::Strong), ["both"]);
    assert_eq!(spanned(words, &Span::Emphasis), ["both"]);
}

#[test]
fn a_loose_list_item_s_later_paragraph_has_no_marker_and_a_task_says_whether_it_is_done() {
    let blocks = parse("- one\n\n  more of one\n- [x] done\n- [ ] to do\n");
    let markers: Vec<Option<Marker>> = blocks
        .iter()
        .map(|block| match block {
            Block::Item { marker, .. } => *marker,
            other => panic!("{other:?} is not an item"),
        })
        .collect();
    assert_eq!(
        markers,
        [
            Some(Marker::Bullet),
            None,
            Some(Marker::Bullet),
            Some(Marker::Bullet)
        ]
    );
    assert_eq!(words(&blocks[1]).text, "more of one");
    assert_eq!(words(&blocks[2]).text, "☑ done");
    assert_eq!(words(&blocks[3]).text, "☐ to do");
}

#[test]
fn words_without_marks_are_one_paragraph_as_they_were() {
    assert_eq!(
        parse("Just words.\nOn two lines."),
        [Block::Paragraph(Inline {
            text: "Just words.\nOn two lines.".into(),
            spans: Vec::new(),
        })]
    );
    assert!(parse("").is_empty());
}

#[test]
fn styles_laid_over_one_another_become_runs_that_do_not_overlap() {
    let bold = HighlightStyle {
        font_weight: Some(FontWeight::BOLD),
        ..Default::default()
    };
    let link = HighlightStyle {
        color: Some(hsla(0.6, 0.8, 0.5, 1.)),
        ..Default::default()
    };
    let marked = HighlightStyle {
        background_color: Some(hsla(0.6, 0.8, 0.5, 0.25)),
        ..Default::default()
    };
    let runs = layered(vec![(0..10, bold), (5..15, link), (3..7, marked)]);
    let ranges: Vec<_> = runs.iter().map(|(range, _)| range.clone()).collect();
    assert_eq!(ranges, [0..3, 3..5, 5..7, 7..10, 10..15]);
    assert_eq!(runs[0].1, bold);
    assert_eq!(runs[1].1, bold.highlight(marked));
    assert_eq!(runs[2].1, bold.highlight(link).highlight(marked));
    assert_eq!(runs[3].1, bold.highlight(link));
    assert_eq!(runs[4].1, link);
    // Runs of the same look that touch are one.
    assert_eq!(layered(vec![(0..2, bold), (2..4, bold)]), [(0..4, bold)]);
    assert!(layered(Vec::new()).is_empty());
}
