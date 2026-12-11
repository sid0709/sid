//! The toolbar's download button, as Chrome's: while files come in, a ring around it fills as they
//! do (a part of it turns when no size is known yet), and a press opens the list of downloads
//! (`chrome/popup/toolbar/downloads.rs`) instead of the downloads page.

use std::f32::consts::{FRAC_PI_2, TAU};

use gpui::{
    AnyElement, Context, PathBuilder, Pixels, Point, canvas, div, point, prelude::*, px, rgb,
};

use crate::{
    chrome::{accent, popup::Popup},
    hint::hint,
    icons::icon,
    lively::Palette,
    window::BrowserWindow,
};

use super::{MENU_BUTTON_SIZE, round_button};

/// How much of the ring is filled: the share of the downloads with a known size that came in, or
/// none while every download under way is of a size not known yet.
pub(crate) fn filled(progress: engine_cef::DownloadProgress) -> Option<f32> {
    let known = progress.active.saturating_sub(progress.unknown);
    (known > 0).then(|| (progress.percent_sum as f32 / (known as f32 * 100.)).clamp(0., 1.))
}

/// The points of an arc of the circle at `center`, from `from` turned `sweep` radians clockwise
/// from the top, a point every few degrees.
pub(crate) fn arc(center: (f32, f32), radius: f32, from: f32, sweep: f32) -> Vec<(f32, f32)> {
    let steps = ((sweep.abs() / TAU) * 72.).ceil().max(1.) as usize;
    (0..=steps)
        .map(|step| {
            let angle = from + sweep * step as f32 / steps as f32 - FRAC_PI_2;
            (
                center.0 + radius * angle.cos(),
                center.1 + radius * angle.sin(),
            )
        })
        .collect()
}

fn stroke(points: &[(f32, f32)], origin: Point<Pixels>, width: f32) -> Option<gpui::Path<Pixels>> {
    let mut builder = PathBuilder::stroke(px(width));
    let mut points = points
        .iter()
        .map(|(x, y)| point(origin.x + px(*x), origin.y + px(*y)));
    builder.move_to(points.next()?);
    for next in points {
        builder.line_to(next);
    }
    builder.build().ok()
}

/// The ring around the button: a faint track, and the part that came in.
fn ring(fill: Option<f32>, turn: f32, palette: Palette) -> impl IntoElement {
    let track = palette.line;
    let ink = accent(palette);
    canvas(
        |_, _, _| (),
        move |bounds, (), window, _| {
            let size = f32::from(bounds.size.width).min(f32::from(bounds.size.height));
            let center = (size / 2., size / 2.);
            let radius = size / 2. - 2.5;
            let width = 2.5;
            if let Some(path) = stroke(&arc(center, radius, 0., TAU), bounds.origin, width) {
                window.paint_path(path, rgb(track));
            }
            let (from, sweep) = match fill {
                Some(fill) => (0., TAU * fill.max(0.02)),
                // A quarter that turns while the size is not known.
                None => (turn, TAU / 4.),
            };
            if let Some(path) = stroke(&arc(center, radius, from, sweep), bounds.origin, width) {
                window.paint_path(path, rgb(ink));
            }
        },
    )
    .absolute()
    .top_0()
    .left_0()
    .size_full()
}

/// The button: a ring and an arrow while files come in, the plain download sign otherwise.
pub(super) fn button(
    browser: &BrowserWindow,
    palette: Palette,
    cx: &Context<BrowserWindow>,
) -> AnyElement {
    let progress = browser.engine.download_progress();
    let receiving = progress.active > progress.paused;
    let open = browser.popup == Some(Popup::Downloads);
    // The unknown-size quarter goes round with the clock.
    let turn = (std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_or(0, |elapsed| elapsed.as_millis())
        % 1200) as f32
        / 1200.
        * TAU;
    round_button("downloads-menu", MENU_BUTTON_SIZE, palette, true)
        .relative()
        .when(open, |button| button.bg(rgb(palette.wash)))
        .tooltip(hint(
            crate::locale::t("Downloads"),
            browser.viewport.overlay_cell(),
            crate::controls::Tones::of(palette).dark,
        ))
        .when(progress.active > 0, |button| {
            button.child(
                div()
                    .absolute()
                    .top(px(3.))
                    .left(px(3.))
                    .size(px(MENU_BUTTON_SIZE - 6.))
                    .child(ring(filled(progress), turn, palette)),
            )
        })
        .child(if receiving {
            icon("down", 15., accent(palette)).into_any_element()
        } else {
            icon("download-circle", 18., palette.ink).into_any_element()
        })
        .on_click(
            cx.listener(|view, _, window, cx| view.toggle_popup(Popup::Downloads, window, cx)),
        )
        .into_any_element()
}

#[cfg(test)]
mod tests {
    use super::{arc, filled};
    use engine_cef::DownloadProgress;

    #[test]
    fn the_ring_fills_with_the_downloads_of_known_size() {
        let progress = |active, unknown, percent_sum| DownloadProgress {
            active,
            paused: 0,
            unknown,
            percent_sum,
        };
        assert_eq!(filled(progress(0, 0, 0)), None);
        assert_eq!(filled(progress(1, 1, 0)), None, "no size known yet");
        assert_eq!(filled(progress(1, 0, 50)), Some(0.5));
        assert_eq!(filled(progress(2, 0, 150)), Some(0.75));
        assert_eq!(filled(progress(3, 1, 100)), Some(0.5));
        assert_eq!(filled(progress(1, 0, 250)), Some(1.0));
    }

    #[test]
    fn an_arc_starts_at_the_top_and_goes_clockwise() {
        let points = arc((10., 10.), 10., 0., std::f32::consts::FRAC_PI_2);
        let (first, last) = (points[0], points[points.len() - 1]);
        assert!((first.0 - 10.).abs() < 1e-4 && (first.1 - 0.).abs() < 1e-4);
        assert!((last.0 - 20.).abs() < 1e-4 && (last.1 - 10.).abs() < 1e-4);
        assert!(points.len() >= 18, "a point every few degrees");
    }
}
