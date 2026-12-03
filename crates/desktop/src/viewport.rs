mod start_page;

use std::{cell::Cell, rc::Rc};

use engine_cef::Viewport;
use gpui::{Context, IntoElement, Window, canvas, div, prelude::*, px, rgb};

use crate::window::BrowserWindow;

#[cfg(target_os = "linux")]
mod offscreen;

#[derive(Default)]
pub(crate) struct ViewportState {
    bounds: Rc<Cell<Option<Viewport>>>,
    #[cfg(target_os = "linux")]
    frames: offscreen::ViewFrames,
}

impl ViewportState {
    pub(crate) fn bounds(&self) -> Option<Viewport> {
        self.bounds.get()
    }

    pub(crate) fn render(
        &self,
        browser: &BrowserWindow,
        page_width: f32,
        palette: crate::lively::Palette,
        window: &Window,
        cx: &Context<BrowserWindow>,
    ) -> impl IntoElement {
        let layout = self.bounds.clone();
        #[cfg(target_os = "linux")]
        let frames = self.frames.clone();
        let area = canvas(
            move |bounds, window, _| {
                layout.set(Some(Viewport {
                    x: bounds.origin.x.to_f64().round() as i32,
                    y: bounds.origin.y.to_f64().round() as i32,
                    width: bounds.size.width.to_f64().round().max(1.) as i32,
                    height: bounds.size.height.to_f64().round().max(1.) as i32,
                    scale: window.scale_factor(),
                }));
            },
            move |_bounds, _, _window, _cx| {
                #[cfg(target_os = "linux")]
                frames.paint(_bounds, _window);
            },
        )
        .absolute()
        .size_full();
        let mut root = div()
            .relative()
            .flex_1()
            .min_h_0()
            .rounded(px(14.))
            .overflow_hidden()
            .border_1()
            .border_color(rgb(palette.line))
            .bg(rgb(palette.plate))
            .key_context("Page")
            .track_focus(&browser.page_focus)
            .child(area);
        if browser.shows_start_page() {
            root = root.child(start_page::render(browser, page_width, palette, window, cx));
        }
        if let Some(error) = &browser.error
            && !browser.shows_start_page()
        {
            root = root.child(div().p_5().text_color(rgb(0x96322c)).child(error.clone()));
        }
        #[cfg(target_os = "linux")]
        let root = if browser.shows_start_page() {
            root
        } else {
            self.bind_input(root, cx)
        };
        root
    }
}
