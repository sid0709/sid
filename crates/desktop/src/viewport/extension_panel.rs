//! An extension's side panel at the right of the page, as Chrome's side panel: a column with the
//! extension's name and a close button over its page, which the engine lays over the column
//! (`engine_cef::Engine::place_extension_panel`), and a divider the person drags to widen it. The
//! column stays as the tabs change, as Chrome's does; Developer Tools docked beside a page take its
//! place while they are open.
//!
//! The column slides open and shut (`motion.rs`). The page goes over it only once it is at its
//! full width, and fades in once it has drawn itself; until then a ring turns in the column.

mod motion;

use std::{
    cell::{Cell, RefCell},
    rc::Rc,
    time::{Duration, Instant},
};

use engine_cef::Viewport;
use gpui::{
    Animation, AnimationExt as _, AnyElement, Context, DragMoveEvent, FontWeight, IntoElement,
    Render, SharedString, Transformation, Window, canvas, div, img, percentage, prelude::*, px,
    rgb,
};

use crate::{icons::icon, lively::Palette, window::BrowserWindow};

use super::{ViewportState, devtools::DIVIDER};

/// The width the column opens at, and its least and most.
const OPEN_WIDTH: f32 = 360.;
const MIN_WIDTH: f32 = 280.;
const MAX_WIDTH: f32 = 640.;
/// The least the page keeps beside the column.
const MIN_PAGE: f32 = 320.;
/// The height of the column's title.
const TITLE: f32 = 40.;

/// The column's width in an area `total` wide when `wanted` is asked: between its least and most,
/// and never so wide that the page falls under its least (a narrow area gives it half).
pub(crate) fn width(total: f32, wanted: f32) -> f32 {
    let total = total.max(0.);
    let lowest = MIN_WIDTH.min(total / 2.);
    let highest = (total - DIVIDER - MIN_PAGE).min(MAX_WIDTH).max(lowest);
    if wanted.is_nan() {
        lowest
    } else {
        wanted.clamp(lowest, highest)
    }
}

/// The width the person gave the column, where its page was drawn last, and the column on
/// screen, coming or going.
#[derive(Default)]
pub(crate) struct PanelLayout {
    wanted: Cell<Option<f32>>,
    bounds: Rc<Cell<Option<Viewport>>>,
    shown: RefCell<Option<motion::Shown>>,
}

/// The divider while it is dragged.
struct DraggedPanelDivider;

/// What follows the pointer in that drag: nothing to see.
struct NoPreview;

impl Render for NoPreview {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        div()
    }
}

impl ViewportState {
    /// Where the side panel's page goes now, while its column is drawn.
    pub(crate) fn extension_panel_bounds(&self) -> Option<Viewport> {
        self.extension_panel.bounds.get()
    }

    /// The column is not drawn now: its page is put out of sight.
    pub(super) fn extension_panel_hidden(&self) {
        self.extension_panel.bounds.set(None);
    }

    /// The page region, with an extension's side panel at its right when one is open.
    pub(super) fn with_extension_panel(
        &self,
        browser: &BrowserWindow,
        page: AnyElement,
        page_width: f32,
        palette: Palette,
        window: &Window,
        cx: &Context<BrowserWindow>,
    ) -> AnyElement {
        let now = Instant::now();
        let open = browser
            .engine
            .extension_panel_id()
            .filter(|_| !browser.full_agent);
        let target = width(
            page_width,
            self.extension_panel.wanted.get().unwrap_or(OPEN_WIDTH),
        );
        let shown = motion::follow(
            self.extension_panel.shown.take(),
            open.as_deref(),
            target,
            now,
        );
        self.extension_panel.shown.replace(shown.clone());
        let Some(shown) = shown else {
            self.extension_panel.bounds.set(None);
            return page;
        };
        let settled = shown.settled(now);
        if !settled {
            // The next frame moves it on.
            window.request_animation_frame();
        }
        let column_width = shown.width(target, now);
        let id = shown.id.clone();
        // Until the page comes into view over it, a ring turns in the column.
        let waiting = shown.opening && !browser.engine.extension_panel_revealed();
        let extension = browser
            .extension_bar
            .all()
            .iter()
            .find(|extension| extension.id == id);
        let name = extension.map_or_else(|| id.clone(), |extension| extension.name.clone());
        let picture = extension
            .and_then(|extension| extension.icon.as_deref())
            .and_then(|path| browser.extension_bar.icon(path))
            .map_or_else(
                || icon("extension", 16., palette.muted).into_any_element(),
                |image| {
                    img(image)
                        .size(px(16.))
                        .flex_none()
                        .rounded(px(3.))
                        .into_any_element()
                },
            );
        // The page goes over the column only once it has its full width.
        let bounds = self.extension_panel.bounds.clone();
        let place = canvas(
            move |area, window, _| {
                bounds.set(settled.then(|| Viewport {
                    x: area.origin.x.to_f64().round() as i32,
                    y: area.origin.y.to_f64().round() as i32,
                    width: area.size.width.to_f64().round().max(1.) as i32,
                    height: area.size.height.to_f64().round().max(1.) as i32,
                    scale: window.scale_factor(),
                }));
            },
            |_, _, _, _| {},
        )
        .absolute()
        .size_full();
        let body = div()
            .relative()
            .flex_1()
            .min_h_0()
            .flex()
            .items_center()
            .justify_center()
            .child(place)
            .when(waiting, |body| {
                body.child(icon("spinner", 20., palette.muted).with_animation(
                    "extension-panel-waiting",
                    Animation::new(Duration::from_millis(900)).repeat(),
                    |ring, turn| ring.with_transformation(Transformation::rotate(percentage(turn))),
                ))
            });
        let title = div()
            .h(px(TITLE))
            .flex_none()
            .flex()
            .items_center()
            .gap(px(8.))
            .pl(px(12.))
            .pr(px(6.))
            .border_b_1()
            .border_color(rgb(palette.line))
            .child(picture)
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .truncate()
                    .text_size(px(13.))
                    .font_weight(FontWeight::SEMIBOLD)
                    .child(SharedString::from(name)),
            )
            .child(
                crate::toolbar::round_button("extension-panel-close", 28., palette, true)
                    .child(icon("close", 12., palette.muted))
                    .on_click(cx.listener(|view, _, _, cx| {
                        view.engine.close_extension_panel();
                        cx.notify();
                    })),
            );
        let column = div()
            .relative()
            .flex_none()
            .w(px(column_width))
            .min_h_0()
            .flex()
            .flex_col()
            .rounded(px(14.))
            .overflow_hidden()
            .border_1()
            .border_color(rgb(palette.line))
            .bg(rgb(palette.plate))
            .child(title)
            .child(body);
        let divider = div()
            .id("extension-panel-divider")
            .flex_none()
            .w(px(DIVIDER))
            .cursor_col_resize()
            .hover(move |style| style.bg(rgb(palette.line)))
            .on_drag(DraggedPanelDivider, |_, _, _, cx| cx.new(|_| NoPreview));
        div()
            .flex()
            .flex_1()
            .min_h_0()
            .min_w_0()
            .child(page)
            .child(divider)
            .child(column)
            .on_drag_move(cx.listener(
                move |view, event: &DragMoveEvent<DraggedPanelDivider>, _, cx| {
                    let total = event.bounds.size.width.to_f64() as f32;
                    let right = event.bounds.right().to_f64() as f32;
                    let pointer = event.event.position.x.to_f64() as f32;
                    // The divider's middle follows the pointer.
                    let wanted = width(total, right - pointer - DIVIDER / 2.);
                    view.viewport.extension_panel.wanted.set(Some(wanted));
                    cx.notify();
                },
            ))
            .into_any_element()
    }
}

#[cfg(test)]
mod tests {
    use super::{DIVIDER, MAX_WIDTH, MIN_PAGE, MIN_WIDTH, width};

    #[test]
    fn the_column_keeps_its_least_its_most_and_room_for_the_page() {
        assert_eq!(width(1400., 360.), 360.);
        assert_eq!(width(1400., 100.), MIN_WIDTH);
        assert_eq!(width(3000., 2000.), MAX_WIDTH);
        assert_eq!(width(900., 800.), 900. - DIVIDER - MIN_PAGE);
        // A narrow area gives the column half, and never panics.
        assert_eq!(width(400., 360.), 200.);
        assert_eq!(width(0., 360.), 0.);
        assert_eq!(width(1400., f32::NAN), MIN_WIDTH);
    }
}
