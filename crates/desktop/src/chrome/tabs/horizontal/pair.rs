//! The two tabs of a split view in the strip across the top, as Chrome draws them: one tab, as wide
//! as any other, in two halves. Each half has its icon, its title and its own ×, and a press, a
//! click, a drag and a right click on a half are those of its tab. With either half in front the
//! tab stands as the tab in front does, on the strip's bottom edge with a flare at each foot, and
//! the half in front lies in a segment of its own; with neither, it is flat and the halves wash
//! under the pointer one by one.

use design_tokens::{Fills, Tokens, over, strip};
use gpui::{Context, Div, SharedString, Stateful, div, prelude::*, px, rgb};

use super::{
    VisualTab,
    tab::{
        Fit, Pads, Parts, Place, flare, line_up_in, tick, title, underline, veil, wash, wash_of,
    },
};
use crate::{
    chrome::tabs::{Skin, audio_button, tab_control, tab_hover, tab_icon},
    lively::Palette,
    window::{BrowserWindow, tab_drag::Axis},
};

/// The line between the two halves: a tick as tall as the one between two tabs.
const SEPARATOR_WIDTH: f32 = 1.;

/// The name the pointer's being over either half of a split view's tab is told by, which takes
/// the tick before it away (each half has a name of its own, for its ×).
pub(super) fn pair_hover(left: browser_core::TabId) -> SharedString {
    format!("pair-hover-{}", left.value()).into()
}

/// How a half is drawn as a control: the tab it is in paints the ground, so a half has none of its
/// own and only washes inside itself.
fn half_skin(palette: Palette) -> Skin {
    let corner: f32 = strip::WASH_RADIUS.into();
    Skin {
        radii: [corner; 4],
        front: palette.surf,
        rest: None,
        hover: None,
    }
}

/// How wide each half of a split view's tab of `width` px is.
pub(super) fn half_width(width: f32) -> f32 {
    (width / 2.).max(0.)
}

/// The tab of a split view, `width` px wide.
pub(super) fn render(
    (left, right): (&VisualTab, &VisualTab),
    browser: &BrowserWindow,
    show_ring: bool,
    width: f32,
    place: Place,
    palette: Palette,
    cx: &Context<BrowserWindow>,
) -> Div {
    let raised = left.selected || right.selected;
    let group = pair_hover(left.tab.id);
    let (fills, tokens) = (Fills::of(palette.dark), Tokens::of(palette.dark));
    let extent = left.extent.max(right.extent);
    let half = half_width(width);
    let halves = [left, right].map(|slot| {
        half_of(
            slot, browser, show_ring, half, raised, palette, fills, tokens, cx,
        )
    });
    let [first, second] = halves;
    div()
        .relative()
        .flex()
        .flex_none()
        .items_center()
        .w(px(width))
        .h(strip::TAB_HEIGHT)
        .rounded_tl(strip::TAB_RADIUS)
        .rounded_tr(strip::TAB_RADIUS)
        .group(group.clone())
        .when(raised, |tab| tab.bg(rgb(palette.surf)))
        .when(extent < 1., |tab| tab.overflow_hidden().opacity(extent))
        .when(place.tick && !raised, |tab| {
            tab.child(tick(group.clone(), place.previous.clone(), fills))
        })
        .when(raised, |tab| {
            let color = rgb(palette.surf);
            tab.child(flare(true, color)).child(flare(false, color))
        })
        .when_some(place.run.filter(|_| !raised), |tab, run| {
            tab.child(underline(run, palette.dark))
        })
        .child(first)
        .child(second)
        .child(
            div()
                .absolute()
                .left(px(half - SEPARATOR_WIDTH / 2.))
                .top(strip::TICK_TOP)
                .bottom(strip::TICK_BOTTOM)
                .w(px(SEPARATOR_WIDTH))
                .bg(fills.tab_tick),
        )
}

/// One half: the tab it stands for, as a control with the icon, the title, and the ×.
#[allow(clippy::too_many_arguments)]
fn half_of(
    slot: &VisualTab,
    browser: &BrowserWindow,
    show_ring: bool,
    width: f32,
    raised: bool,
    palette: Palette,
    fills: Fills,
    tokens: Tokens,
    cx: &Context<BrowserWindow>,
) -> Stateful<Div> {
    let tab = &slot.tab;
    let in_front = slot.selected;
    let fit = Fit::of_half(width, raised);
    let hover = tab_hover(tab.id);
    let control = tab_control(
        tab,
        false,
        false,
        browser.tab_look(tab.id, Axis::Across),
        half_skin(palette),
        palette,
        cx,
    )
    .group(hover.clone())
    .flex_1()
    .min_w_0()
    .h_full();
    // The half in front lies in a segment on the tab; the other, and both of a tab that is not in
    // front, wash under the pointer.
    let control = if raised && in_front {
        control.child(wash_of(Some(fills.ghost)))
    } else if raised {
        control.child(wash_of(None).group_hover(hover.clone(), move |style| style.bg(fills.ghost)))
    } else {
        control.child(wash(hover.clone(), fills))
    };
    let parts = Parts {
        glyph: tab_icon(tab, browser, 16., palette.muted, palette, show_ring),
        audio: (tab.audible || tab.muted).then(|| audio_button(tab, palette, cx)),
        title: fit.title.then(|| title(tab, in_front, palette)),
    };
    // As on a tab: the × takes room from the title on a tab in front, and comes over the end of the
    // title with the pointer on the others, on a veil of the tab's own colour.
    let ground = over(rgb(palette.canvas), fills.tab_wash);
    control
        .child(line_up_in(div(), fit, raised, parts, Pads::HALF))
        .when(fit.close && !raised, |half| {
            half.child(veil(hover.clone(), ground))
        })
        .when(fit.close, |half| {
            half.child(super::tab::close(tab.id, raised, hover, fills, tokens, cx))
        })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::chrome::tabs::horizontal::layout::{MAX_TAB_WIDTH, MIN_ACTIVE_WIDTH, MIN_TAB_WIDTH};

    /// A split view's tab is as wide as any other tab and its halves share the width, so that it
    /// never takes more room than the one tab it stands for.
    #[test]
    fn the_halves_of_a_split_tab_share_the_width_of_one_tab() {
        for width in [MIN_TAB_WIDTH, MIN_ACTIVE_WIDTH, 150., MAX_TAB_WIDTH] {
            assert_eq!(2. * half_width(width), width);
        }
    }

    /// With either half in front the tab always has a × for each half, however crowded the strip:
    /// the strip never makes the tab in front narrower than `MIN_ACTIVE_WIDTH`.
    #[test]
    fn a_split_tab_in_front_always_offers_a_close_button_for_each_half() {
        for width in [MIN_ACTIVE_WIDTH, 140., 180., MAX_TAB_WIDTH] {
            let fit = Fit::of_half(half_width(width), true);
            assert!(fit.close, "{width} px");
        }
    }

    #[test]
    fn a_half_in_front_never_has_a_title_without_its_close_button() {
        for width in (0..=300).map(|width| width as f32) {
            let fit = Fit::of_half(width, true);
            assert!(fit.close || !fit.title, "{width} px");
        }
    }

    /// A half has a title once there is room for a few letters of it beside the ×, and a half that
    /// is not in front offers its × to the pointer only when the title keeps that room.
    #[test]
    fn a_half_shows_its_title_before_it_offers_its_close_button_to_the_pointer() {
        let fits = |width: f32, raised: bool| {
            let fit = Fit::of_half(width, raised);
            (fit.close, fit.title)
        };
        assert_eq!(fits(57., true), (false, false));
        assert_eq!(fits(58., true), (true, false));
        assert_eq!(fits(84., true), (true, true));
        assert_eq!(fits(59., false), (false, false));
        assert_eq!(fits(60., false), (false, true));
        assert_eq!(fits(84., false), (true, true));
    }
}
