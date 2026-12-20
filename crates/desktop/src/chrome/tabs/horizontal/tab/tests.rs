//! The measures of a tab of the strip, and where its parts stand at every width.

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
                    // The tab in front keeps room for its ×; the others let the × come over
                    // the end of the title, on a veil, while the pointer is over them.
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

/// A hover cannot give the title room for the × of a tab that is not in front, so a veil lies
/// behind the ×: it covers the × and a little to its left, ends with the wash that lies in the tab
/// (3 px from its end, with that wash's height), and fades in over 14 px before them.
#[test]
fn the_veil_covers_the_close_button_and_stays_in_the_wash() {
    let mut app = TestAppContext::single();
    let cx = app.add_empty_window();
    let width = 160.;
    cx.draw(point(px(0.), px(0.)), size(px(400.), px(60.)), |_, _| {
        div()
            .relative()
            .w(px(width))
            .h(strip::TAB_HEIGHT)
            .child(
                veil(
                    "veil-test".into(),
                    Rgba {
                        r: 1.,
                        g: 1.,
                        b: 1.,
                        a: 1.,
                    },
                )
                .debug_selector(|| "veil".into()),
            )
            .child(close_frame().debug_selector(|| "close".into()))
    });
    let veil = bounds(cx, "veil");
    let close = bounds(cx, "close");
    assert!(
        near(veil.right(), width - 3.),
        "ends with the wash: {veil:?}"
    );
    assert!(near(veil.top(), 4.) && near(veil.bottom(), 34.), "{veil:?}");
    assert!(near(veil.size.width, 14. + 29.), "fade and solid: {veil:?}");
    assert!(
        near(veil.left(), f32::from(close.left()) - 4. - 14.) && veil.right() >= close.right(),
        "covers the ×: {veil:?} over {close:?}"
    );
    assert!(veil.top() <= close.top() && veil.bottom() >= close.bottom());
}
