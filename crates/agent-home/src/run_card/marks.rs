//! What says how things stand on the card of a run: the dot before its title, the mark of each step, and the bar of its
//! plan. All of it stands still.

use design_tokens::{AGENT_MARK, Tokens, run};
use gpui::{Div, FontWeight, Rgba, Transformation, div, percentage, prelude::*, px};
use sid_harness::{milestones::State, mission::board::Stage};

use super::Stands;
use crate::assets::sf_icon_w;

/// How a step stands.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Mark {
    /// The run went on from it, or ended well at it.
    Done,
    /// The run is at it.
    Now,
    /// The run is at it and waits, its tab with the person.
    Held,
    /// The run waits at it for the person.
    Waiting,
    ToCome,
    Failed,
    Stopped,
}

impl Mark {
    /// The mark of the step a run that stands so is at, or ended at.
    pub(super) fn at(stands: Stands) -> Self {
        match stands {
            Stands::Working => Self::Now,
            Stands::Answer | Stands::Leave | Stands::Hand => Self::Waiting,
            Stands::Taken => Self::Held,
            Stands::Done | Stands::Over => Self::Done,
            Stands::Stopped => Self::Stopped,
            Stands::Failed => Self::Failed,
        }
    }

    /// The mark of a stage of a plan whose run stands so.
    pub(super) fn of(stage: &Stage, stands: Stands) -> Self {
        match stage.state {
            State::Waiting => Self::ToCome,
            State::Now => Self::at(stands),
            State::Done => Self::Done,
            State::Failed => Self::Failed,
        }
    }

    /// Its colour on the bar.
    pub(super) fn segment(self, dark: bool) -> Rgba {
        let (t, own) = (Tokens::of(dark), run::Colors::of(dark));
        match self {
            Self::Done => t.success_dot,
            Self::Now => own.running,
            Self::Waiting => t.waiting_dot,
            Self::Failed => t.error_dot,
            Self::Held | Self::Stopped => t.primary_disabled,
            Self::ToCome => own.to_come,
        }
    }
}

/// The dot before the title: the colours of the agent while it works, else that of how the run stands.
pub(super) fn dot(stands: Stands, dark: bool) -> Div {
    let t = Tokens::of(dark);
    let dot = div().flex_none().size(run::DOT);
    let color = match stands {
        Stands::Working => {
            let quarter = |at: usize| div().size(run::DOT / 2.).bg(AGENT_MARK[at]);
            return dot
                .flex()
                .flex_wrap()
                .child(quarter(0).rounded_tl(run::DOT))
                .child(quarter(1).rounded_tr(run::DOT))
                .child(quarter(3).rounded_bl(run::DOT))
                .child(quarter(2).rounded_br(run::DOT));
        }
        Stands::Answer | Stands::Leave | Stands::Hand => t.waiting_dot,
        Stands::Done => t.success_dot,
        Stands::Failed => t.error_dot,
        Stands::Taken | Stands::Stopped | Stands::Over => t.primary_disabled,
    };
    dot.rounded_full().bg(color)
}

/// The mark of a step, in the place it has beside the first line of the step's words.
pub(super) fn mark(mark: Mark, dark: bool) -> Div {
    let (t, own) = (Tokens::of(dark), run::Colors::of(dark));
    let circle = |wash: Rgba| {
        div()
            .size(run::MARK_WIDTH)
            .rounded_full()
            .flex()
            .items_center()
            .justify_center()
            .bg(wash)
    };
    let sign = |sign: &'static str, color: Rgba, wash: Rgba| {
        circle(wash)
            .text_size(px(11.))
            .line_height(px(11.))
            .font_weight(FontWeight::BOLD)
            .text_color(color)
            .child(sign)
    };
    let ring = |color: Rgba| {
        div()
            .size(px(run::RING))
            .rounded_full()
            .border(px(1.5))
            .border_color(color)
    };
    let mark = match mark {
        Mark::Done => circle(own.tick_wash).child(sf_icon_w("check", 11., "2.6", own.tick)),
        Mark::Now => colored_ring(),
        Mark::Held | Mark::ToCome => ring(t.ink_disabled),
        Mark::Waiting => sign("?", t.waiting, own.waiting_wash),
        Mark::Failed => sign("!", t.error, own.failed_wash),
        Mark::Stopped => sign("–", t.ink_secondary, t.fill_track),
    };
    div()
        .flex_none()
        .w(run::MARK_WIDTH)
        .h(run::MARK_HEIGHT)
        .flex()
        .items_center()
        .justify_center()
        .child(mark)
}

/// A ring of the agent's four colours, a quarter each.
fn colored_ring() -> Div {
    let quarter = |at: usize| {
        sf_icon_w("quarter", run::RING, "3.4", AGENT_MARK[at])
            .absolute()
            .top_0()
            .left_0()
            .with_transformation(Transformation::rotate(percentage(at as f32 / 4.)))
    };
    div()
        .relative()
        .size(px(run::RING))
        .children((0..4).map(quarter))
}

/// How far a plan is: a segment for each of its stages.
pub(super) fn bar(stages: &[Stage], stands: Stands, dark: bool) -> Div {
    let segment = |stage: &Stage| {
        div()
            .flex_1()
            .h(run::SEGMENT)
            .rounded(run::SEGMENT / 2.)
            .bg(Mark::of(stage, stands).segment(dark))
    };
    div()
        .flex()
        .gap(run::SEGMENT_GAP)
        .children(stages.iter().map(segment))
}
