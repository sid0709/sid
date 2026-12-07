use browser_core::GroupColor;
use gpui::{Context, Div, Stateful, div, prelude::*, px, rgb};

use crate::{
    lively::Palette,
    toolbar::close_button,
    window::{BrowserWindow, tab_drag::Axis},
};

use super::super::{
    VisualTab, audio_button, group_tone, tab_close, tab_control, tab_hover, tab_icon, tab_title,
};

/// The narrowest tab that shows a title with no × beside it. The icon and the padding take 43 px,
/// so the title gets what is left.
const TITLE_WIDTH: f32 = 44.;
/// The narrowest inactive tab that offers its ×, which shows while the pointer is over the tab.
const INACTIVE_CLOSE_WIDTH: f32 = 96.;
/// The narrowest active tab that shows its ×: 10 px of padding, the 15 px icon, a 4 px gap on each
/// side of the room between, the 24 px button, 4 px of padding, and the 1 px outline on each side.
const CLOSE_WIDTH: f32 = 64.;
/// The narrowest active tab that shows its title beside its ×. The title gets `width - 71` px: the
/// padding, the icon, the button, two gaps and the outline take the rest.
const ACTIVE_TITLE_WIDTH: f32 = 104.;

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

    /// Whether the icon sits at the leading edge and the × at the trailing one, with the title
    /// between them. A tab with neither title nor × centers its icon.
    fn at_edges(self) -> bool {
        self.close || self.title
    }
}

pub(super) fn render(
    slot: &VisualTab,
    browser: &BrowserWindow,
    show_ring: bool,
    width: f32,
    palette: Palette,
    cx: &Context<BrowserWindow>,
) -> Stateful<Div> {
    let tab = &slot.tab;
    let selected = slot.selected;
    let fit = Fit::of(width, selected, tab.pinned);
    let hover = tab_hover(tab.id);
    let row = tab_control(
        tab,
        selected,
        slot.closing,
        browser.tab_look(tab.id, Axis::Across),
        12.,
        palette,
        cx,
    )
    .group(hover.clone())
    .flex_none()
    .w(px(width))
    .h(px(34.))
    .when(selected, |row| {
        row.border_1()
            .border_color(rgb(palette.line))
            .shadow(palette.tab_lift())
    })
    .when(slot.extent < 1., |row| {
        row.overflow_hidden().opacity(slot.extent)
    });
    line_up(
        row,
        fit,
        Parts {
            glyph: tab_icon(tab, browser, 15., palette.muted, palette, show_ring),
            audio: (tab.audible || tab.muted).then(|| audio_button(tab, palette, cx)),
            title: fit.title.then(|| tab_title(tab, selected, palette)),
            group: tab.group.as_ref().map(|_| group_underline(tab.group_color)),
            close: fit.close.then(|| {
                if slot.closing {
                    close_button(palette)
                } else {
                    tab_close(tab.id, selected, hover, palette, cx)
                }
            }),
        },
    )
}

/// The parts of a tab, built and waiting to be lined up.
struct Parts {
    glyph: Div,
    audio: Option<Stateful<Div>>,
    title: Option<Div>,
    group: Option<Div>,
    close: Option<Stateful<Div>>,
}

/// Lines the parts of a tab up in its row: the icon at the leading edge, the × at the trailing
/// one, and the title between them. Without room for a title the × still keeps the trailing edge,
/// so it does not slide into the middle of the tab as the strip fills up.
fn line_up(row: Stateful<Div>, fit: Fit, parts: Parts) -> Stateful<Div> {
    // What takes the room between the icon and the ×: the title, or, with none, nothing but room.
    // (An auto margin on the × would leave it a gap short of the edge.)
    let between = parts.title.or_else(|| fit.close.then(div));
    row.gap(px(if fit.title { 8. } else { 4. }))
        .when(!fit.at_edges(), |row| row.justify_center())
        .when(fit.at_edges(), |row| {
            row.pl(px(10.)).pr(px(if fit.close { 4. } else { 10. }))
        })
        .child(parts.glyph)
        .children(parts.audio)
        .children(between.map(|between| between.flex_1().min_w_0()))
        .children(parts.group)
        .children(parts.close)
}

/// The bar under a tab that belongs to a group, in the group's color.
fn group_underline(color: GroupColor) -> Div {
    div()
        .absolute()
        .left(px(10.))
        .right(px(10.))
        .bottom(px(0.))
        .h(px(3.))
        .rounded(px(2.))
        .bg(rgb(group_tone(color)))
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
            (63., false, false),
            (64., true, false),
            (76., true, false),
            (103., true, false),
            (104., true, true),
            (112., true, true),
            (216., true, true),
        ] {
            assert_eq!(fit(width, true), (close, title), "active, {width} px");
        }
    }

    #[test]
    fn an_inactive_tab_is_laid_out_as_it_was() {
        for (width, close, title) in [
            (36., false, false),
            (43., false, false),
            (44., false, true),
            (67., false, true),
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
            for width in [34., 36., 112., 216.] {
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

    /// Draws a row `width` px wide with stand-ins for the parts of a tab, lined up as the strip
    /// lines them up, and says what fit. The active tab has its 1 px outline.
    fn draw(cx: &mut VisualTestContext, width: f32, selected: bool, audio: bool) -> Fit {
        let fit = Fit::of(width, selected, false);
        let row = div()
            .id("tab")
            .flex()
            .items_center()
            .w(px(width))
            .h(px(34.))
            .when(selected, |row| row.border_1());
        let parts = Parts {
            glyph: div()
                .size(px(15.))
                .flex_none()
                .debug_selector(|| "icon".into()),
            audio: audio.then(|| part("audio", 14.)),
            title: fit.title.then(|| div().debug_selector(|| "title".into())),
            group: None,
            close: fit.close.then(|| part("close", 24.)),
        };
        cx.draw(point(px(0.), px(0.)), size(px(400.), px(34.)), |_, _| {
            line_up(row, fit, parts)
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

    /// The reason for `line_up`: with no room for a title, the × used to slide into the middle of
    /// the tab, next to the icon.
    #[test]
    fn the_close_button_keeps_the_trailing_edge_at_every_width() {
        for selected in [true, false] {
            for audio in [false, true] {
                for width in [36., 44., 50., 60., 76., 85., 96., 104., 112., 150., 216.] {
                    // The speaker, the icon and the × together need more room than a narrow tab has.
                    if audio && width < 112. {
                        continue;
                    }
                    let mut app = TestAppContext::single();
                    let cx = app.add_empty_window();
                    let fit = draw(cx, width, selected, audio);
                    let outline = if selected { 1. } else { 0. };
                    let which = format!(
                        "{} tab, {width} px, speaker: {audio}",
                        if selected { "active" } else { "inactive" }
                    );
                    let icon = bounds(cx, "icon");
                    if fit.at_edges() {
                        assert!(
                            near(icon.left(), outline + 10.),
                            "icon at the start: {which}"
                        );
                    } else {
                        assert!(near(icon.center().x, width / 2.), "icon centered: {which}");
                    }
                    if fit.close {
                        let close = bounds(cx, "close");
                        assert!(
                            near(close.right(), width - outline - 4.),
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
                        let end = if fit.close {
                            bounds(cx, "close").left() - px(8.)
                        } else {
                            px(width - outline - 10.)
                        };
                        assert!(
                            near(title.right(), f32::from(end)),
                            "title up to the end: {which}"
                        );
                    }
                }
            }
        }
    }
}
