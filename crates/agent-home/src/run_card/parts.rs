//! The parts of the card of a run: its head, a row of its steps, the chips under one, and its buttons.

use design_tokens::{Tokens, radius, run};
use gpui::{
    Div, FontWeight, Pixels, Rgba, SharedString, Stateful, Transformation, div, percentage,
    prelude::*, px,
};
use sid_harness::{milestones::State, resource::ResourceKind};

use super::{
    Chip, Draw, RunCard, Says, Stands,
    cut::cut,
    marks::{self, Mark},
    steps::Row,
};
use crate::{assets::sf_icon_w, named::Named as _, resource_tile::resource_tile};

/// The room a fold has beside its words.
const FOLD_PAD: Pixels = px(8.);

/// The dot, the title with what the run understood under it when the card is open, and how the run stands.
pub(super) fn head(
    key: usize,
    run: &RunCard<'_>,
    stands: Stands,
    open: bool,
    draw: &Draw<'_>,
    dark: bool,
) -> Div {
    let t = Tokens::of(dark);
    let title = (draw.words)(run.title);
    let title = if open {
        title
    } else {
        cut(title, run.title, run::TITLE_LINE, t.card)
    };
    let title = title
        .named(move || format!("run-{key}-title"))
        .text_size(px(14.))
        .line_height(run::TITLE_LINE)
        .font_weight(FontWeight::SEMIBOLD);
    let detail = run.detail.lines().filter(|_| open).map(|line| {
        (draw.words)(line)
            .text_size(px(12.))
            .line_height(px(17.))
            .text_color(t.ink_secondary)
    });
    // In a narrow panel the status goes under the title.
    div()
        .flex()
        .flex_wrap()
        .items_start()
        .gap(run::HEAD_GAP)
        .child(
            div()
                .flex_none()
                .h(run::TITLE_LINE)
                .flex()
                .items_center()
                .child(marks::dot(stands, dark)),
        )
        .child(
            div()
                .flex_1()
                .min_w(px(120.))
                .flex()
                .flex_col()
                .gap(px(4.))
                .child(title)
                .children(detail),
        )
        .children(status(key, run, stands, draw, dark))
}

/// How the run stands, in words; none for a run of which that was not kept.
fn status(
    key: usize,
    run: &RunCard<'_>,
    stands: Stands,
    draw: &Draw<'_>,
    dark: bool,
) -> Option<Div> {
    let t = Tokens::of(dark);
    let (color, wash) = match stands {
        Stands::Working | Stands::Done => (t.ink, t.fill_hover),
        Stands::Taken | Stands::Stopped => (t.ink_secondary, t.fill_hover),
        Stands::Answer | Stands::Leave | Stands::Hand => (t.waiting, t.waiting_wash),
        Stands::Failed => (t.error, t.error_wash),
        Stands::Over => return None,
    };
    let stages = run.stages.len();
    let done = run.stages.iter().filter(|stage| stage.state == State::Done);
    let says = if stands == Stands::Working && stages > 0 {
        Says::Stage((done.count() + 1).min(stages), stages)
    } else {
        Says::Stands(stands)
    };
    Some(label(
        format!("run-{key}-status"),
        (draw.say)(says),
        color,
        wash,
    ))
}

/// Words in a box of their own at the end of the title's line.
pub(super) fn label(name: String, words: String, color: Rgba, wash: Rgba) -> Div {
    div()
        .named(move || name)
        .flex_none()
        .h(run::STATUS_HEIGHT)
        .px(px(8.))
        .flex()
        .items_center()
        .rounded(radius::button(22.))
        .bg(wash)
        .text_size(px(12.))
        .line_height(px(16.))
        .font_weight(FontWeight::SEMIBOLD)
        .text_color(color)
        .whitespace_nowrap()
        .child(words)
}

/// How strong the words of a step with this mark are.
pub(super) fn weight(mark: Mark, dark: bool) -> (FontWeight, Rgba) {
    let t = Tokens::of(dark);
    match mark {
        Mark::Now | Mark::Waiting | Mark::Failed => (FontWeight::SEMIBOLD, t.ink),
        Mark::ToCome => (FontWeight::MEDIUM, t.ink_tertiary),
        Mark::Done | Mark::Held | Mark::Stopped => (FontWeight::MEDIUM, t.ink),
    }
}

/// A step: its mark, its words, and what stands under them. `whole`: its words are not cut to two lines.
pub(super) fn row(row: Row<'_>, whole: bool, draw: &Draw<'_>, dark: bool) -> Div {
    let t = Tokens::of(dark);
    let (weight, color) = weight(row.mark, dark);
    let words = |text: &str, whole: bool, line: Pixels| {
        let words = (!text.is_empty()).then(|| (draw.words)(text))?;
        let words = if whole {
            words
        } else {
            cut(words, text, line, t.card)
        };
        Some(words.line_height(line))
    };
    let own = words(row.words, whole, px(20.)).map(|words| {
        words
            .text_size(px(14.))
            .font_weight(weight)
            .text_color(color)
    });
    let under = |text: &str, whole: bool, color: Rgba| {
        let words = words(text, whole, px(18.));
        words.map(|words| words.text_size(px(13.)).text_color(color))
    };
    let said = under(row.said, true, t.ink_secondary);
    let now = match row.held {
        Some(held) => under(held, true, t.waiting),
        None if row.said.is_empty() => under(row.now, false, t.ink_secondary),
        None => under(row.now, false, t.ink_tertiary),
    };
    let line = run::Colors::of(dark).chip_line;
    let chips = row.chips.iter().map(|chip| chip_of(chip, draw, dark));
    let site = row.site.map(|(icon, name)| {
        boxed(line)
            .child(icon)
            .child(div().min_w_0().truncate().child(name))
    });
    let under: Vec<Div> = chips.chain(site).collect();
    div()
        .flex()
        .items_start()
        .gap(run::MARK_GAP)
        .child(marks::mark(row.mark, dark))
        .child(
            div()
                .flex_1()
                .min_w_0()
                .flex()
                .flex_col()
                .gap(px(2.))
                .children(own)
                .children(said)
                .children(now)
                .when(!under.is_empty(), |words| {
                    words.child(
                        div()
                            .flex()
                            .flex_wrap()
                            .gap(px(6.))
                            .pt(px(4.))
                            .children(under),
                    )
                }),
        )
}

/// A chip with a line round it.
fn boxed(line: Rgba) -> Div {
    div()
        .h(run::CHIP_HEIGHT)
        .min_w_0()
        .max_w_full()
        .pl(px(4.))
        .pr(px(8.))
        .flex()
        .items_center()
        .gap(px(6.))
        .rounded(radius::button(24.))
        .border_1()
        .border_color(line)
        .text_size(px(12.))
        .line_height(px(16.))
        .font_weight(FontWeight::MEDIUM)
}

fn chip_of(chip: &Chip<'_>, draw: &Draw<'_>, dark: bool) -> Div {
    let t = Tokens::of(dark);
    match *chip {
        Chip::Used {
            kind,
            title,
            failed,
        } => {
            let words = if failed {
                (draw.say)(Says::Failed(title))
            } else {
                title.to_owned()
            };
            let memory = kind == ResourceKind::Memory;
            boxed(run::Colors::of(dark).chip_line)
                .when(failed, |chip| chip.text_color(t.error))
                .child(resource_tile(memory, title, 16., dark))
                .child(div().min_w_0().truncate().child(words))
        }
        Chip::Said(words) => {
            let first = words.lines().find(|line| !line.trim().is_empty());
            let words = first.unwrap_or(words).trim();
            div()
                .h(run::SAID_HEIGHT)
                .min_w_0()
                .max_w_full()
                .pl(px(7.))
                .pr(px(9.))
                .flex()
                .items_center()
                .gap(px(5.))
                .rounded(radius::button(22.))
                .bg(t.fill_hover)
                .text_size(px(12.))
                .line_height(px(16.))
                .font_weight(FontWeight::SEMIBOLD)
                .child(sf_icon_w("check", 11., "2.6", t.ink))
                .child(
                    div()
                        .min_w_0()
                        .truncate()
                        .child((draw.say)(Says::You(words))),
                )
        }
    }
}

/// A button of the card. `main`: the one that lets a run that waits go on, in ink.
pub(super) fn button(name: String, words: String, main: bool, dark: bool) -> Stateful<Div> {
    let t = Tokens::of(dark);
    let button = div()
        .id(SharedString::from(name.clone()))
        .named(move || name)
        .flex_none()
        .h(run::BUTTON_HEIGHT)
        .px(px(12.))
        .flex()
        .items_center()
        .rounded(radius::button(30.))
        .text_size(px(13.))
        .line_height(px(16.))
        .font_weight(FontWeight::MEDIUM)
        .whitespace_nowrap()
        .cursor_pointer()
        .child(words);
    if main {
        button
            .bg(t.primary)
            .text_color(t.on_primary)
            .hover(move |style| style.bg(t.primary_hover))
    } else {
        button
            .border_1()
            .border_color(t.hairline_strong)
            .text_color(t.ink)
            .hover(move |style| style.bg(t.hover_ghost))
    }
}

/// A row of folds, whose words are in line with the card's.
pub(super) fn folds() -> Div {
    div().flex().flex_wrap().gap(px(4.)).ml(-FOLD_PAD)
}

/// Words that open or fold a part of the card, with an arrow that points up while a press would fold it or shows what
/// is above.
pub(super) fn fold(name: String, words: String, up: bool, dark: bool) -> Stateful<Div> {
    let t = Tokens::of(dark);
    let arrow = sf_icon_w("chev", 12., "2", t.ink_tertiary);
    let arrow = if up {
        arrow.with_transformation(Transformation::rotate(percentage(0.5)))
    } else {
        arrow
    };
    div()
        .id(SharedString::from(name.clone()))
        .named(move || name)
        .flex_none()
        .h(run::FOLD_HEIGHT)
        .px(FOLD_PAD)
        .flex()
        .items_center()
        .gap(px(4.))
        .rounded(radius::button(26.))
        .text_size(px(12.))
        .line_height(px(16.))
        .font_weight(FontWeight::MEDIUM)
        .text_color(t.ink_secondary)
        .whitespace_nowrap()
        .cursor_pointer()
        .hover(move |style| style.bg(t.hover_ghost))
        .child(words)
        .child(arrow)
}
