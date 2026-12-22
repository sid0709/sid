//! The pieces of a run's task that are worked on side by side, as a card of their own under the run's: how many are done,
//! and what each of them does now or how it ended. A press on a piece shows its page. The panel and Full Agent draw it
//! alike: what it shows, and when, is decided here.

use std::rc::Rc;

use design_tokens::{Tokens, radius, run, shadow};
use gpui::{
    ClickEvent, Context, Div, FontWeight, SharedString, Stateful, Transformation, Window, div,
    percentage, prelude::*, px,
};
use sid_harness::mission::{Crew, Piece, PieceState};

use super::{
    Stands,
    cut::cut,
    marks::{self, Mark},
    parts,
};
use crate::{assets::sf_icon_w, named::Named as _};

#[cfg(test)]
mod tests;

/// How many pieces a folded card shows.
const FEW: usize = 5;
/// The room round a piece that a press takes, beside its words and between two of them.
const ROW_PAD: gpui::Pixels = px(8.);

/// A crew for its card.
pub struct CrewCard<'a> {
    /// Tells this card's elements apart from every other's.
    pub key: String,
    pub crew: &'a Crew,
    /// The person opened the whole list.
    pub open: bool,
    /// The card asks for the person's word that they did what a piece waits for: nothing else on the screen does.
    pub asks_word: bool,
    pub dark: bool,
}

/// A press on the card.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CrewPress {
    /// Shows the page of the piece at this place of the list, counted from 0.
    Show(usize),
    /// Shows the whole list, or a few of it again.
    Open(bool),
    /// The person did what the pieces that wait need.
    Continue,
}

/// What the card says of its own, for the view to say in the person's language.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CrewSays {
    /// So many pieces are done, of so many.
    Done(usize, usize),
    /// Shows the whole list, of so many.
    ShowAll(usize),
    ShowFewer,
    /// The person did what the pieces that wait need.
    Continue,
}

/// The card. A press on it goes to `press`; `say` says its words in the person's language.
pub fn crew_card<V: 'static>(
    card: CrewCard<'_>,
    say: &dyn Fn(CrewSays) -> String,
    cx: &Context<V>,
    press: impl Fn(&mut V, CrewPress, &mut Window, &mut Context<V>) + 'static,
) -> Div {
    let CrewCard {
        key,
        crew,
        open,
        asks_word,
        dark,
    } = card;
    let t = Tokens::of(dark);
    let press = Rc::new(press);
    let pressed = |what: CrewPress| {
        let press = press.clone();
        cx.listener(move |view, _: &ClickEvent, window, cx| press(view, what, window, cx))
    };
    let own = run::Colors::of(dark);
    let edge = if crew.waits() {
        own.edge_waiting
    } else if crew.is_over() {
        own.edge
    } else {
        own.edge_working
    };
    let of = crew.pieces.len();
    let head = div()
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
                .child(marks::dot(stands(crew), dark)),
        )
        .child(
            cut(
                div().child(crew.title.clone()),
                &crew.title,
                run::TITLE_LINE,
                t.card,
            )
            .flex_1()
            .min_w(px(120.))
            .text_size(px(14.))
            .line_height(run::TITLE_LINE)
            .font_weight(FontWeight::SEMIBOLD),
        )
        .child(parts::label(
            format!("{key}-count"),
            say(CrewSays::Done(crew.count(PieceState::Done), of)),
            t.ink,
            t.fill_hover,
        ));
    let rows: Vec<Stateful<Div>> = shown(crew, open)
        .into_iter()
        .map(|at| {
            let piece = &crew.pieces[at];
            let row = row(format!("{key}-piece-{at}"), piece, open, dark);
            if !has_page(piece) {
                return row;
            }
            row.cursor_pointer()
                .hover(move |style| style.bg(t.hover_ghost))
                .on_click(pressed(CrewPress::Show(at)))
        })
        .collect();
    let fold = (of > FEW).then(|| {
        let says = if open {
            CrewSays::ShowFewer
        } else {
            CrewSays::ShowAll(of)
        };
        parts::folds().child(
            parts::fold(format!("{key}-all"), say(says), open, dark)
                .on_click(pressed(CrewPress::Open(!open))),
        )
    });
    let word = (asks_word && crew.waits()).then(|| {
        let words = say(CrewSays::Continue);
        div().flex().child(
            parts::button(format!("{key}-continue"), words, true, dark)
                .on_click(pressed(CrewPress::Continue)),
        )
    });
    let bar = bar(&key, crew, dark);
    div()
        .named(move || key)
        .flex()
        .flex_col()
        .gap(run::GAP)
        .p(run::PAD)
        .rounded(run::RADIUS)
        .bg(t.card)
        .shadow(shadow(edge))
        .child(head)
        .child(bar)
        .child(
            div()
                .flex()
                .flex_col()
                .gap(px(1.))
                .mx(-ROW_PAD)
                .children(rows),
        )
        .children(fold)
        .children(word)
}

/// How the crew stands as a whole. One that needs the person says so first; and it went well when anything of it was done:
/// what was not is in the list.
fn stands(crew: &Crew) -> Stands {
    let any = |state| crew.count(state) > 0;
    match () {
        _ if any(PieceState::NeedsPerson) => Stands::Hand,
        _ if !crew.is_over() => Stands::Working,
        _ if any(PieceState::Done) => Stands::Done,
        _ if any(PieceState::Failed) => Stands::Failed,
        _ => Stands::Stopped,
    }
}

/// The places of the pieces the card shows, in the order of the list. Folded, that is a few of them: the ones the person has
/// something to do for come before those at work, then those that went wrong.
fn shown(crew: &Crew, open: bool) -> Vec<usize> {
    let mut places: Vec<usize> = (0..crew.pieces.len()).collect();
    if !open && places.len() > FEW {
        places.sort_by_key(|at| match crew.pieces[*at].state {
            PieceState::NeedsPerson => 0,
            PieceState::Working => 1,
            PieceState::Failed => 2,
            PieceState::Waiting => 3,
            PieceState::Done => 4,
            PieceState::Left => 5,
        });
        places.truncate(FEW);
        places.sort_unstable();
    }
    places
}

/// Whether a piece has a page to show: its tab while it is worked on or needs the person, and later the page it was on.
fn has_page(piece: &Piece) -> bool {
    matches!(piece.state, PieceState::Working | PieceState::NeedsPerson) || !piece.page.is_empty()
}

fn mark(state: PieceState) -> Mark {
    match state {
        PieceState::Waiting => Mark::ToCome,
        PieceState::Working => Mark::Now,
        PieceState::Done => Mark::Done,
        PieceState::NeedsPerson => Mark::Waiting,
        PieceState::Failed => Mark::Failed,
        PieceState::Left => Mark::Stopped,
    }
}

/// A piece: its mark, its title, and under it what it does or how it ended. What it needs of the person is said whole in the
/// open list, and in two lines before.
fn row(name: String, piece: &Piece, open: bool, dark: bool) -> Stateful<Div> {
    let t = Tokens::of(dark);
    let mark = mark(piece.state);
    let (weight, color) = parts::weight(mark, dark);
    let needs = piece.state == PieceState::NeedsPerson;
    let line = px(18.);
    let said = (!piece.said.is_empty()).then(|| {
        let words = div().child(piece.said.clone());
        let words = match (needs, open) {
            (true, true) => words,
            (true, false) => cut(words, &piece.said, line, t.card),
            (false, _) => words.truncate(),
        };
        let color = if needs { t.waiting } else { t.ink_secondary };
        words.text_size(px(13.)).line_height(line).text_color(color)
    });
    let arrow = has_page(piece).then(|| {
        let arrow = sf_icon_w("chev", 12., "2", t.ink_tertiary)
            .with_transformation(Transformation::rotate(percentage(0.75)));
        div()
            .flex_none()
            .h(run::MARK_HEIGHT)
            .flex()
            .items_center()
            .child(arrow)
    });
    div()
        .id(SharedString::from(name.clone()))
        .named(move || name)
        .flex()
        .items_start()
        .gap(run::MARK_GAP)
        .px(ROW_PAD)
        .py(px(4.))
        .rounded(radius::button(36.))
        .child(marks::mark(mark, dark))
        .child(
            div()
                .flex_1()
                .min_w_0()
                .flex()
                .flex_col()
                .child(
                    div()
                        .truncate()
                        .text_size(px(14.))
                        .line_height(px(20.))
                        .font_weight(weight)
                        .text_color(color)
                        .child(piece.title.clone()),
                )
                .children(said),
        )
        .children(arrow)
}

/// How far the crew is: a segment for each way its pieces stand, as long as they are many.
fn bar(key: &str, crew: &Crew, dark: bool) -> Div {
    let ways = [
        PieceState::Done,
        PieceState::NeedsPerson,
        PieceState::Failed,
        PieceState::Working,
        PieceState::Waiting,
        PieceState::Left,
    ];
    let segments = ways.into_iter().filter_map(|state| {
        let pieces = crew.count(state);
        (pieces > 0).then(|| {
            let mut segment = div()
                .named(|| format!("{key}-bar-{state:?}"))
                .h(run::SEGMENT)
                .min_w(run::SEGMENT)
                .flex_basis(px(0.))
                .rounded(run::SEGMENT / 2.)
                .bg(mark(state).segment(dark));
            segment.style().flex_grow = Some(pieces as f32);
            segment
        })
    });
    div().flex().gap(run::SEGMENT_GAP).children(segments)
}
