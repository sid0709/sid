//! A tab of the strip across the top, as the canvas draws it: it stands on the strip's bottom edge
//! with round top corners. In front it is the surface's own color and flares into it with a curve
//! at each foot; under the pointer a wash lies inside it and its × shows; between two tabs there is
//! a short tick.

use browser_core::{GroupColor, Tab};
use design_tokens::{Fills, Tokens, over, strip};
use gpui::{
    Context, Div, FontWeight, MouseButton, PathBuilder, Rgba, SharedString, Stateful, canvas, div,
    linear_color_stop, linear_gradient, point, prelude::*, px, rgb,
};

use crate::{
    chrome::plain,
    icons::icon,
    lively::Palette,
    window::{BrowserWindow, tab_drag::Axis},
};

use super::super::{Skin, VisualTab, audio_button, hue, tab_control, tab_hover, tab_icon};

/// What a tab leaves for its icon at the start, and for the title at the end, with the × beside it
/// or not.
const PAD_LEFT: f32 = 12.;
const PAD_RIGHT: f32 = 10.;
const PAD_RIGHT_CLOSE: f32 = 30.;
/// The narrowest inactive tab that shows a title: after the icon and its gap there is room for a
/// few letters.
const TITLE_WIDTH: f32 = 66.;
/// The narrowest inactive tab that offers its ×, which shows while the pointer is over the tab. The
/// title beside it keeps 30 px.
const INACTIVE_CLOSE_WIDTH: f32 = 96.;
/// The narrowest active tab that shows its ×: the icon, a gap, and the button's 20 px with 8 px
/// from the edge.
const CLOSE_WIDTH: f32 = 62.;
/// The narrowest active tab that shows its title beside its ×: 30 px of title.
const ACTIVE_TITLE_WIDTH: f32 = 96.;

// The strip never makes the active tab narrower than `MIN_ACTIVE_WIDTH`, so the active tab always
// has its title, and it only has a title beside its ×.
const _: () = assert!(super::MIN_ACTIVE_WIDTH >= ACTIVE_TITLE_WIDTH);
const _: () = assert!(ACTIVE_TITLE_WIDTH >= CLOSE_WIDTH);

/// The same for a half of a split view's tab, which has less room to spare: with its ×, the icon,
/// and 24 px of the title. The half in front has its × first and its title after it; another keeps
/// its × for the pointer, as a tab that is not in front does.
const HALF_CLOSE_WIDTH: f32 = 58.;
const HALF_TITLE_WIDTH: f32 = 84.;
const HALF_BARE_TITLE_WIDTH: f32 = 60.;

/// What a tab of a given width has room for.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) struct Fit {
    /// The × is drawn. An inactive tab's only shows while the pointer is over the tab.
    pub(super) close: bool,
    /// The title is drawn.
    pub(super) title: bool,
}

impl Fit {
    pub(super) fn of(width: f32, selected: bool, pinned: bool) -> Self {
        if pinned {
            Self {
                close: false,
                title: false,
            }
        } else if selected {
            Self {
                close: width >= CLOSE_WIDTH,
                title: width >= ACTIVE_TITLE_WIDTH,
            }
        } else {
            Self {
                close: width >= INACTIVE_CLOSE_WIDTH,
                title: width >= TITLE_WIDTH,
            }
        }
    }

    /// What a half of a split view's tab, `width` wide, has room for. `raised` is whether the tab
    /// stands as the tab in front does, which is when either half is in front.
    pub(super) fn of_half(width: f32, raised: bool) -> Self {
        if raised {
            Self {
                close: width >= HALF_CLOSE_WIDTH,
                title: width >= HALF_TITLE_WIDTH,
            }
        } else {
            Self {
                close: width >= HALF_TITLE_WIDTH,
                title: width >= HALF_BARE_TITLE_WIDTH,
            }
        }
    }

    /// Whether the icon sits at the leading edge with the title after it. A tab with neither title
    /// nor × centers its icon.
    fn at_edges(self) -> bool {
        self.close || self.title
    }
}

/// A tab's group, where the tab is in it: the line under the group's tabs runs from the label to
/// the last of them.
#[derive(Clone, Copy)]
pub(super) struct Run {
    pub color: GroupColor,
    pub last: bool,
}

/// Where a tab stands among its neighbours, which decides what is drawn between them.
#[derive(Clone, Default)]
pub(super) struct Place {
    /// A tick on its left edge: it follows a tab that is not in front, and is not the first of
    /// its run.
    pub tick: bool,
    /// The hover group of the tab before it (a split view's tab has one for the two halves),
    /// whose being under the pointer takes the tick away too.
    pub previous: Option<SharedString>,
    pub run: Option<Run>,
}

pub(super) fn render(
    slot: &VisualTab,
    browser: &BrowserWindow,
    show_ring: bool,
    width: f32,
    place: Place,
    palette: Palette,
    cx: &Context<BrowserWindow>,
) -> Stateful<Div> {
    let tab = &slot.tab;
    let selected = slot.selected;
    let fit = Fit::of(width, selected, tab.pinned);
    let hover = tab_hover(tab.id);
    let (fills, tokens) = (Fills::of(palette.dark), Tokens::of(palette.dark));
    let control = tab_control(
        tab,
        selected,
        slot.closing,
        browser.tab_look(tab.id, Axis::Across),
        Skin::strip(palette),
        palette,
        cx,
    )
    .group(hover.clone())
    .flex_none()
    .w(px(width))
    .h(strip::TAB_HEIGHT)
    .when(slot.extent < 1., |row| {
        row.overflow_hidden().opacity(slot.extent)
    })
    .when(!selected, |row| row.child(wash(hover.clone(), fills)))
    .when(place.tick && !selected, |row| {
        row.child(tick(hover.clone(), place.previous.clone(), fills))
    })
    .when(selected, |row| {
        let color = rgb(palette.surf);
        row.child(flare(true, color)).child(flare(false, color))
    })
    // The group's line runs under the tab in front too: it is in the group as much as the others.
    .when_some(place.run, |row, run| {
        row.child(underline(run, selected, palette.dark))
    });
    let parts = Parts {
        glyph: tab_icon(tab, browser, 16., palette.muted, palette, show_ring),
        audio: (tab.audible || tab.muted).then(|| audio_button(tab, palette, cx)),
        title: fit.title.then(|| title(tab, selected, palette)),
    };
    // The × takes room from the title always on the tab in front. On the others it shows over the
    // end of the title while the pointer is over the tab: a hover cannot change a layout, so the
    // title cannot make room for it, and a veil of the tab's own colour keeps the two apart.
    let lined = line_up(div(), fit, selected, parts);
    let ground = over(rgb(palette.canvas), fills.tab_wash);
    control
        .child(lined)
        .when(fit.close && !selected && !slot.closing, |row| {
            row.child(veil(hover.clone(), ground))
        })
        .when(fit.close && !slot.closing, |row| {
            row.child(close(tab.id, selected, hover, fills, tokens, cx))
        })
}

/// The parts of a tab, built and waiting to be lined up.
pub(super) struct Parts {
    pub(super) glyph: Div,
    pub(super) audio: Option<Stateful<Div>>,
    pub(super) title: Option<Div>,
}

/// What a tab leaves at its start and end, and between its icon and its title.
#[derive(Clone, Copy)]
pub(super) struct Pads {
    pub left: f32,
    pub right: f32,
    pub right_close: f32,
    pub gap: f32,
}

impl Pads {
    /// A tab's.
    const TAB: Self = Self {
        left: PAD_LEFT,
        right: PAD_RIGHT,
        right_close: PAD_RIGHT_CLOSE,
        gap: 8.,
    };

    /// A half of a split view's tab: a little closer in at both ends.
    pub(super) const HALF: Self = Self {
        left: 10.,
        right: 8.,
        right_close: 28.,
        gap: 6.,
    };
}

/// Lines the parts of a tab up in its row: the icon at the leading edge and the title after it,
/// which takes the rest. `with_close` leaves the room the × takes at the end. The × itself is not
/// in the row: it stands at the tab's edge, so it does not slide into the middle of the tab as the
/// strip fills up.
fn line_up(row: Div, fit: Fit, with_close: bool, parts: Parts) -> Div {
    line_up_in(row, fit, with_close, parts, Pads::TAB)
}

/// The same with the room a tab leaves told.
pub(super) fn line_up_in(row: Div, fit: Fit, with_close: bool, parts: Parts, pads: Pads) -> Div {
    row.size_full()
        .flex()
        .items_center()
        .gap(px(if fit.title { pads.gap } else { 4. }))
        // The text sits a little above the middle, so that it is the middle of the part of the tab
        // above its foot.
        .pb(px(3.))
        .when(!fit.at_edges(), |row| row.justify_center())
        .when(fit.at_edges(), |row| {
            row.pl(px(pads.left)).pr(px(if with_close && fit.close {
                pads.right_close
            } else {
                pads.right
            }))
        })
        .child(parts.glyph)
        .children(parts.audio)
        .children(parts.title.map(|title| title.flex_1().min_w_0()))
}

/// The × of a tab, 20 px, 8 px in from the tab's end. On a tab that is not in front it comes with
/// the pointer, as a chip of its own with rounded corners, so that it is seen against the veil.
pub(super) fn close(
    id: browser_core::TabId,
    selected: bool,
    group: SharedString,
    fills: Fills,
    tokens: Tokens,
    cx: &Context<BrowserWindow>,
) -> Stateful<Div> {
    let wash = if selected {
        tokens.hover_ghost
    } else {
        fills.ghost_cool
    };
    close_frame()
        .id(("tab-close", id.value()))
        .flex()
        .items_center()
        .justify_center()
        .rounded(strip::CLOSE_RADIUS)
        .cursor_pointer()
        .hover(move |style| style.bg(wash))
        .child(icon("tab-close", 12., plain(tokens.ink_icon)))
        .when(!selected, |button| {
            button
                .bg(fills.ghost)
                .opacity(0.)
                .group_hover(group, |style| style.opacity(1.))
        })
        .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
        .on_click(cx.listener(move |view, _, window, cx| {
            cx.stop_propagation();
            view.close(id, window, cx);
        }))
}

/// Where the × stands, as the canvas puts it: 20 px, 8 px in from the tab's end and 9 px down.
fn close_frame() -> Div {
    div()
        .absolute()
        .right(strip::CLOSE_END)
        .top(strip::CLOSE_TOP)
        .size(strip::CLOSE)
}

/// What keeps a long title from running under the × of a tab while the pointer is over it: the
/// colour the wash gives the tab, solid behind the × and a little to its left, and fading out
/// further left. It lies inside the wash, with its corners, and shows and goes with it.
pub(super) fn veil(group: SharedString, ground: Rgba) -> Div {
    let clear = Rgba { a: 0., ..ground };
    let solid = strip::CLOSE_END - strip::WASH_INSET_X + strip::CLOSE + px(4.);
    div()
        .absolute()
        .right(strip::WASH_INSET_X)
        .top(strip::WASH_INSET_TOP)
        .bottom(strip::WASH_INSET_BOTTOM)
        .flex()
        .opacity(0.)
        .group_hover(group, |style| style.opacity(1.))
        .child(div().w(strip::CLOSE_FADE).h_full().bg(linear_gradient(
            90.,
            linear_color_stop(clear, 0.),
            linear_color_stop(ground, 1.),
        )))
        .child(
            div()
                .w(solid)
                .h_full()
                .bg(ground)
                .rounded_tr(strip::WASH_RADIUS)
                .rounded_br(strip::WASH_RADIUS),
        )
}

/// The wash that lies inside a tab while the pointer is over it, in from its edges so that the
/// tick and the flares have room.
pub(super) fn wash(group: SharedString, fills: Fills) -> Div {
    wash_of(None).group_hover(group, move |style| style.bg(fills.tab_wash))
}

/// The place of a wash inside a tab, with the colour it has at rest, if it has one.
pub(super) fn wash_of(rest: Option<Rgba>) -> Div {
    div()
        .absolute()
        .left(strip::WASH_INSET_X)
        .right(strip::WASH_INSET_X)
        .top(strip::WASH_INSET_TOP)
        .bottom(strip::WASH_INSET_BOTTOM)
        .rounded(strip::WASH_RADIUS)
        .when_some(rest, |wash, rest| wash.bg(rest))
}

/// The short line between two tabs, on the left of the second. It goes while the pointer is over
/// either of the two.
pub(super) fn tick(group: SharedString, previous: Option<SharedString>, fills: Fills) -> Div {
    let line = div()
        .size_full()
        .bg(fills.tab_tick)
        .group_hover(group, |style| style.opacity(0.));
    div()
        .absolute()
        .left(px(-2.))
        .top(strip::TICK_TOP)
        .bottom(strip::TICK_BOTTOM)
        .w(px(1.))
        .when_some(previous, |tick, previous| {
            tick.group_hover(previous, |style| style.opacity(0.))
        })
        .child(line)
}

/// A tab's name as the canvas sets it: 13 px on 18, 600 on the tab in front and 500 on the others
/// (the rows of the sidebar are 14 on 20).
pub(super) fn title(tab: &Tab, selected: bool, palette: Palette) -> Div {
    div()
        .truncate()
        .text_size(px(13.))
        .line_height(px(18.))
        .text_color(rgb(palette.ink))
        .font_weight(if selected {
            FontWeight::SEMIBOLD
        } else {
            crate::lively::MEDIUM
        })
        .child(SharedString::from(tab.label().to_owned()))
}

/// The bar under a tab that belongs to a group, in the group's color: it joins the next tab's, so
/// that the group has one line from its label to its last tab. Under the tab in front (`raised`) it
/// runs under the tab's feet as well, which flare out over the ends of its neighbours' lines.
pub(super) fn underline(run: Run, raised: bool, dark: bool) -> Div {
    let feet = if raised { -strip::FLARE } else { px(0.) };
    let line = div()
        .absolute()
        .left(feet)
        .bottom(px(0.))
        .h(strip::GROUP_LINE)
        .rounded_tl(px(2.))
        .rounded_tr(px(2.))
        .bg(hue(run.color).tone(dark).icon)
        .opacity(0.55);
    if run.last {
        line.right(px(4.))
    } else if raised {
        line.right(feet)
    } else {
        line.right(px(-2.))
    }
}

/// The curve that joins the tab in front to the surface at one foot: a square, less the quarter
/// of a circle that has its middle at the square's corner by the tab's top, in the surface's color.
pub(super) fn flare(left: bool, color: Rgba) -> impl IntoElement {
    // A quarter of a circle by one cubic curve: the handles are this part of the radius long.
    const ARC: f32 = 0.552_284_7;
    let size = strip::FLARE;
    canvas(
        |_, _, _| (),
        move |bounds, (), window, _| {
            let (x, y, r) = (bounds.origin.x, bounds.origin.y, bounds.size.width);
            let handle = r * ARC;
            let mut path = PathBuilder::fill();
            if left {
                path.move_to(point(x + r, y));
                path.line_to(point(x + r, y + r));
                path.line_to(point(x, y + r));
                path.cubic_bezier_to(
                    point(x + r, y),
                    point(x + handle, y + r),
                    point(x + r, y + handle),
                );
            } else {
                path.move_to(point(x, y));
                path.line_to(point(x, y + r));
                path.line_to(point(x + r, y + r));
                path.cubic_bezier_to(
                    point(x, y),
                    point(x + r - handle, y + r),
                    point(x, y + handle),
                );
            }
            path.close();
            if let Ok(path) = path.build() {
                window.paint_path(path, color);
            }
        },
    )
    .absolute()
    .bottom(px(0.))
    .when(left, |flare| flare.left(-size))
    .when(!left, |flare| flare.right(-size))
    .size(size)
}

#[cfg(test)]
mod tests;
