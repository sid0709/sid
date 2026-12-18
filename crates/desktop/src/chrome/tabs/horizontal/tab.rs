//! A tab of the strip across the top, as the canvas draws it: it stands on the strip's bottom edge
//! with round top corners. In front it is the surface's own color and flares into it with a curve
//! at each foot; under the pointer a wash lies inside it and its × shows; between two tabs there is
//! a short tick.

use browser_core::{GroupColor, Tab, TabId};
use design_tokens::{Fills, Tokens, strip};
use gpui::{
    Context, Div, FontWeight, MouseButton, PathBuilder, Rgba, SharedString, Stateful, canvas, div,
    point, prelude::*, px, rgb,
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
#[derive(Clone, Copy, Default)]
pub(super) struct Place {
    /// A tick on its left edge: it follows a tab that is not in front, and is not the first of
    /// its run.
    pub tick: bool,
    /// The tab before it, whose being under the pointer takes the tick away too.
    pub previous: Option<TabId>,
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
        row.child(tick(hover.clone(), place.previous.map(tab_hover), fills))
    })
    .when(selected, |row| {
        let color = rgb(palette.surf);
        row.child(flare(true, color)).child(flare(false, color))
    })
    .when_some(place.run.filter(|_| !selected), |row, run| {
        row.child(underline(run, palette.dark))
    });
    let parts = Parts {
        glyph: tab_icon(tab, browser, 16., palette.muted, palette, show_ring),
        audio: (tab.audible || tab.muted).then(|| audio_button(tab, palette, cx)),
        title: fit.title.then(|| title(tab, selected, palette)),
    };
    // The × takes room from the title while it shows: always on the tab in front, and under the
    // pointer on the others.
    let lined = line_up(div(), fit, selected, parts).when(fit.close && !selected, |row| {
        row.group_hover(hover.clone(), |style| style.pr(px(PAD_RIGHT_CLOSE)))
    });
    control
        .child(lined)
        .when(fit.close && !slot.closing, |row| {
            row.child(close(tab.id, selected, hover, tokens, cx))
        })
}

/// The parts of a tab, built and waiting to be lined up.
struct Parts {
    glyph: Div,
    audio: Option<Stateful<Div>>,
    title: Option<Div>,
}

/// Lines the parts of a tab up in its row: the icon at the leading edge and the title after it,
/// which takes the rest. `with_close` leaves the room the × takes at the end. The × itself is not
/// in the row: it stands at the tab's edge, so it does not slide into the middle of the tab as the
/// strip fills up.
fn line_up(row: Div, fit: Fit, with_close: bool, parts: Parts) -> Div {
    row.size_full()
        .flex()
        .items_center()
        .gap(px(if fit.title { 8. } else { 4. }))
        // The text sits a little above the middle, so that it is the middle of the part of the tab
        // above its foot.
        .pb(px(3.))
        .when(!fit.at_edges(), |row| row.justify_center())
        .when(fit.at_edges(), |row| {
            row.pl(px(PAD_LEFT)).pr(px(if with_close && fit.close {
                PAD_RIGHT_CLOSE
            } else {
                PAD_RIGHT
            }))
        })
        .child(parts.glyph)
        .children(parts.audio)
        .children(parts.title.map(|title| title.flex_1().min_w_0()))
}

/// The × of a tab, 20 px, 7 px in from the tab's end.
fn close(
    id: browser_core::TabId,
    selected: bool,
    group: SharedString,
    tokens: Tokens,
    cx: &Context<BrowserWindow>,
) -> Stateful<Div> {
    let wash = tokens.hover_ghost;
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

/// The wash that lies inside a tab while the pointer is over it, in from its edges so that the
/// tick and the flares have room.
fn wash(group: SharedString, fills: Fills) -> Div {
    div()
        .absolute()
        .left(strip::WASH_INSET_X)
        .right(strip::WASH_INSET_X)
        .top(strip::WASH_INSET_TOP)
        .bottom(strip::WASH_INSET_BOTTOM)
        .rounded(strip::WASH_RADIUS)
        .group_hover(group, move |style| style.bg(fills.tab_wash))
}

/// The short line between two tabs, on the left of the second. It goes while the pointer is over
/// either of the two.
fn tick(group: SharedString, previous: Option<SharedString>, fills: Fills) -> Div {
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
fn title(tab: &Tab, selected: bool, palette: Palette) -> Div {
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
/// that the group has one line from its label to its last tab.
fn underline(run: Run, dark: bool) -> Div {
    let line = div()
        .absolute()
        .left(px(0.))
        .bottom(px(0.))
        .h(strip::GROUP_LINE)
        .rounded_tl(px(2.))
        .rounded_tr(px(2.))
        .bg(hue(run.color).tone(dark).icon)
        .opacity(0.55);
    if run.last {
        line.right(px(4.))
    } else {
        line.right(px(-2.))
    }
}

/// The curve that joins the tab in front to the surface at one foot: a square, less the quarter
/// of a circle that has its middle at the square's corner by the tab's top, in the surface's color.
fn flare(left: bool, color: Rgba) -> impl IntoElement {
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
mod tests {
    use gpui::{Bounds, Pixels, TestAppContext, VisualTestContext, point, size};

    use super::*;

    fn fit(width: f32, selected: bool) -> (bool, bool) {
        let fit = Fit::of(width, selected, false);
        (fit.close, fit.title)
    }

    #[test]
    fn an_active_tab_shows_its_close_button_and_then_its_title() {
        // (width, close, title)
        for (width, close, title) in [
            (36., false, false),
            (44., false, false),
            (61., false, false),
            (62., true, false),
            (76., true, false),
            (95., true, false),
            (96., true, true),
            (120., true, true),
            (216., true, true),
        ] {
            assert_eq!(fit(width, true), (close, title), "active, {width} px");
        }
    }

    #[test]
    fn an_inactive_tab_offers_its_close_button_to_the_pointer_when_the_title_keeps_room() {
        for (width, close, title) in [
            (36., false, false),
            (65., false, false),
            (66., false, true),
            (80., false, true),
            (95., false, true),
            (96., true, true),
            (216., true, true),
        ] {
            assert_eq!(fit(width, false), (close, title), "inactive, {width} px");
        }
    }

    #[test]
    fn a_pinned_tab_shows_only_its_icon() {
        for selected in [false, true] {
            for width in [34., 42., 44., 112., 216.] {
                let fit = Fit::of(width, selected, true);
                assert_eq!((fit.close, fit.title), (false, false), "{width} px");
            }
        }
    }

    #[test]
    fn an_active_tab_never_has_a_title_without_its_close_button() {
        for width in (0..=300).map(|width| width as f32) {
            let fit = Fit::of(width, true, false);
            assert!(fit.close || !fit.title, "{width} px");
        }
    }

    /// A stand-in for a part of a tab.
    fn part(name: &'static str, extent: f32) -> Stateful<Div> {
        div()
            .id(name)
            .size(px(extent))
            .flex_none()
            .debug_selector(move || name.into())
    }

    /// Draws a tab `width` px wide with stand-ins for its parts, lined up as the strip lines them
    /// up, and says what fit.
    fn draw(cx: &mut VisualTestContext, width: f32, selected: bool, audio: bool) -> Fit {
        let fit = Fit::of(width, selected, false);
        let parts = Parts {
            glyph: div()
                .size(px(16.))
                .flex_none()
                .debug_selector(|| "icon".into()),
            audio: audio.then(|| part("audio", 14.)),
            title: fit.title.then(|| div().debug_selector(|| "title".into())),
        };
        cx.draw(point(px(0.), px(0.)), size(px(400.), px(38.)), |_, _| {
            div()
                .relative()
                .w(px(width))
                .h(strip::TAB_HEIGHT)
                .child(line_up(div(), fit, selected, parts))
                .when(fit.close, |tab| {
                    tab.child(close_frame().debug_selector(|| "close".into()))
                })
        });
        fit
    }

    fn bounds(cx: &mut VisualTestContext, name: &'static str) -> Bounds<Pixels> {
        cx.debug_bounds(name)
            .unwrap_or_else(|| panic!("{name} was not drawn"))
    }

    fn near(actual: Pixels, expected: f32) -> bool {
        (f32::from(actual) - expected).abs() < 0.51
    }

    /// The reason for taking the × out of the row: with no room for a title it used to slide into
    /// the middle of the tab, next to the icon.
    #[test]
    fn the_close_button_keeps_the_trailing_edge_at_every_width() {
        for selected in [true, false] {
            for audio in [false, true] {
                for width in [36., 44., 50., 62., 76., 85., 96., 104., 120., 150., 216.] {
                    // The speaker, the icon and the × together need more room than a narrow tab has.
                    if audio && width < 112. {
                        continue;
                    }
                    let mut app = TestAppContext::single();
                    let cx = app.add_empty_window();
                    let fit = draw(cx, width, selected, audio);
                    let which = format!(
                        "{} tab, {width} px, speaker: {audio}",
                        if selected { "active" } else { "inactive" }
                    );
                    let icon = bounds(cx, "icon");
                    if fit.at_edges() {
                        assert!(near(icon.left(), PAD_LEFT), "icon at the start: {which}");
                    } else {
                        assert!(near(icon.center().x, width / 2.), "icon centered: {which}");
                    }
                    if fit.close {
                        let close = bounds(cx, "close");
                        assert!(
                            near(close.right(), width - 8.),
                            "× at the end: {which}: icon {icon:?}, × {close:?}"
                        );
                        assert!(close.left() >= icon.right(), "× clear of the icon: {which}");
                    }
                    if fit.title {
                        let title = bounds(cx, "title");
                        assert!(
                            title.left() >= icon.right(),
                            "title after the icon: {which}"
                        );
                        // The tab in front keeps room for its ×; the others take it only while
                        // the pointer is over them.
                        let end = if selected && fit.close {
                            width - PAD_RIGHT_CLOSE
                        } else {
                            width - PAD_RIGHT
                        };
                        assert!(near(title.right(), end), "title up to the end: {which}");
                    }
                }
            }
        }
    }
}
