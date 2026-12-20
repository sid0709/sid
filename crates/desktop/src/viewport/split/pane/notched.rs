//! A pane whose chip stands in a notch of its page's corner, as Chrome's does. The page's window is cut
//! by the engine (`engine_cef::Notch`); what Sid draws below the cut is the pane's ring, which steps
//! in round the notch, the page's fill, and the chip: a × alone on the pane in front, the site's mark,
//! its name and a × on the other (`notch` is the geometry the ring, the page and the cut share).

use browser_core::Tab;
use design_tokens::Fills;
use gpui::{
    Context, Div, MouseButton, MouseDownEvent, PathBuilder, Pixels, Point, SharedString, Stateful,
    TextRun, Window, canvas, div, point, prelude::*, px, rgb,
};

use crate::{
    chrome::{accent, popup::Popup},
    lively::Palette,
    window::BrowserWindow,
};

use super::{MARGIN, NAME_MAX, close, frame_radius, label, name, notch, site_mark};

/// How wide the cut is for the pane's chip: round a × alone on the pane in front, round the site's
/// mark, its name and a × on the other; never more than the frame (`frame` wide) leaves for it.
pub(super) fn cut(tab: &Tab, in_front: bool, frame: f32, window: &Window) -> f32 {
    if in_front {
        notch::width(None, frame)
    } else {
        let name = text_width(window, &label(tab)).min(NAME_MAX);
        notch::width(Some(name), frame)
    }
}

/// How wide `text` is at the size of a chip's name, in the face the chrome is drawn in.
fn text_width(window: &Window, text: &SharedString) -> f32 {
    let run = TextRun {
        len: text.len(),
        font: gpui::font(design_tokens::text::FAMILY),
        color: gpui::black(),
        background_color: None,
        underline: None,
        strikethrough: None,
    };
    window
        .text_system()
        .shape_line(text.clone(), px(12.), &[run], None)
        .width
        .to_f64() as f32
}

/// The page's card, which the window's native view is laid over: no fill, no shadow and no corners of
/// its own, since the page is cut to the notch and the fill under it is drawn by `art`.
pub(super) fn card() -> Div {
    div().relative().flex_1().min_w_0().min_h_0()
}

/// The pane's frame: the card inside a margin, with the drawing under it (`art`) and the chip over
/// the corner the card leaves.
pub(super) fn frame(art: impl IntoElement, card: Div, chip: impl IntoElement) -> Div {
    div()
        .relative()
        .flex_1()
        .min_h_0()
        .flex()
        .flex_col()
        .p(px(MARGIN))
        .child(art)
        .child(card)
        .child(chip)
}

/// What the pane draws under its page and round it, over the frame, with a notch `cut` wide: the
/// page's fill (what shows of a page that has not come yet, of a blank pane and of a page that
/// ended: `ended`), and the ring, bright and 2 px on the pane in front, faint and 1 px on the other.
/// The ring goes round the notch, and the page keeps its margin from it all the way.
pub(super) fn art(cut: f32, in_front: bool, ended: bool, palette: Palette) -> impl IntoElement {
    let fill = if ended {
        palette.plate
    } else {
        palette.surface
    };
    let (width, color) = if in_front {
        (2., accent(palette))
    } else {
        (1., palette.outline)
    };
    canvas(
        |_, _, _| (),
        move |bounds, (), window, _| {
            let (across, down) = (f32::from(bounds.size.width), f32::from(bounds.size.height));
            let outer = frame_radius();
            let page = notch::outline(across, down, cut, outer, MARGIN);
            if let Some(path) = path(&page, bounds.origin, None) {
                window.paint_path(path, rgb(fill));
            }
            let ring = notch::outline(across, down, cut, outer, width / 2.);
            if let Some(path) = path(&ring, bounds.origin, Some(width)) {
                window.paint_path(path, rgb(color));
            }
        },
    )
    .absolute()
    .inset_0()
    .size_full()
}

/// The closed outline as a path from `origin`: filled, or a line `stroke` wide.
fn path(
    outline: &[(f32, f32)],
    origin: Point<Pixels>,
    stroke: Option<f32>,
) -> Option<gpui::Path<Pixels>> {
    let mut builder = match stroke {
        Some(width) => PathBuilder::stroke(px(width)),
        None => PathBuilder::fill(),
    };
    let mut points = outline
        .iter()
        .map(|(x, y)| point(origin.x + px(*x), origin.y + px(*y)));
    builder.move_to(points.next()?);
    for next in points {
        builder.line_to(next);
    }
    builder.close();
    builder.build().ok()
}

/// What the chip is made of before it has anything in it: the notch, `cut` wide, at the frame's
/// bottom right, where the ring steps in round it.
fn chip_shell(id: browser_core::TabId, cut: f32) -> Stateful<Div> {
    div()
        .id(("split-chip", id.value()))
        .absolute()
        .right_0()
        .bottom_0()
        .w(px(cut))
        .h(px(notch::HEIGHT))
        .flex()
        .items_center()
}

/// The chip of a pane, in its notch.
pub(super) fn chip(
    browser: &BrowserWindow,
    tab: &Tab,
    in_front: bool,
    cut: f32,
    palette: Palette,
    cx: &Context<BrowserWindow>,
) -> Stateful<Div> {
    let id = tab.id;
    let fills = Fills::of(palette.dark);
    let chip = chip_shell(id, cut).on_mouse_down(
        MouseButton::Right,
        cx.listener(move |view, event: &MouseDownEvent, window, cx| {
            cx.stop_propagation();
            view.show_context(Popup::Tab(id), event.position, window, cx);
        }),
    );
    let close = close(id, notch::CLOSE, palette, fills, cx);
    if in_front {
        return chip.justify_center().child(close);
    }
    chip.gap(px(notch::GAP))
        .pl(px(notch::PAD_LEFT))
        .pr(px(notch::PAD_RIGHT))
        .rounded(px(notch::RADIUS))
        .cursor_pointer()
        .hover(move |style| style.bg(fills.ghost))
        .child(site_mark(browser, tab, palette))
        .child(name(tab, palette))
        .child(close)
        .on_click(cx.listener(move |view, _, window, cx| view.show_only(id, window, cx)))
}

#[cfg(test)]
mod tests;
