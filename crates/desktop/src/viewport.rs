mod devtools;
mod extension_panel;
pub(crate) mod native_settings;
mod split;
mod start_page;

pub(crate) use start_page::asset as start_asset;

use std::{cell::Cell, rc::Rc};

use browser_core::{RendererExit, TabId};
use engine_cef::{Notch, OverlayRect, Viewport};
use gpui::{Context, Div, FontWeight, IntoElement, Window, canvas, div, prelude::*, px, rgb};

use crate::{icons::icon, lively::Palette, locale::t, window::BrowserWindow};

#[cfg(target_os = "linux")]
mod offscreen;

/// Cuts the page's view open where the element holding this is drawn, so that it shows
/// over the page.
pub(crate) fn capture(overlay: Rc<Cell<Option<OverlayRect>>>, radius: i32) -> impl IntoElement {
    canvas(
        move |bounds, _, _| {
            overlay.set(Some(OverlayRect {
                x: bounds.left().to_f64().floor() as i32,
                y: bounds.top().to_f64().floor() as i32,
                width: bounds.size.width.to_f64().ceil() as i32,
                height: bounds.size.height.to_f64().ceil() as i32,
                radius,
            }));
        },
        |_, _, _, _| {},
    )
    .absolute()
    .inset_0()
    .size_full()
}

/// Each side of a split view: its tab and where its page is drawn.
type SplitBounds = [(Option<browser_core::TabId>, Option<Viewport>); 2];

#[derive(Default)]
pub(crate) struct ViewportState {
    bounds: Rc<Cell<Option<Viewport>>>,
    split_bounds: Rc<Cell<SplitBounds>>,
    /// The corner each side of a split view gives up to its chip, where the engine can cut one
    /// (`split::pane`); none where the chip hangs under the pane.
    #[cfg_attr(not(target_os = "macos"), allow(dead_code))]
    split_notches: Rc<Cell<[Option<Notch>; 2]>>,
    /// How much of a split view's width the left page has, as its divider was dragged to (none
    /// yet: half).
    split_ratio: Cell<f32>,
    overlay: Rc<Cell<Option<OverlayRect>>>,
    /// A card that stays over the page (the default-browser card), which the engine cuts apart from
    /// `overlay`: a form of Sid's and the card stand over the page at once.
    card: Rc<Cell<Option<OverlayRect>>>,
    /// Developer Tools docked beside the page: each tab's width for them, and where they are.
    devtools: devtools::DevToolsLayout,
    /// An extension's side panel at the right of the page: its width, and where it is.
    extension_panel: extension_panel::PanelLayout,
    #[cfg(target_os = "linux")]
    frames: offscreen::ViewFrames,
    #[cfg(target_os = "linux")]
    split_frames: offscreen::ViewFrames,
}

impl ViewportState {
    pub(crate) fn bounds(&self) -> Option<Viewport> {
        self.bounds.get()
    }

    pub(crate) fn capture_overlay(&self, radius: i32) -> impl IntoElement {
        capture(self.overlay.clone(), radius)
    }

    /// Cuts the page open where the element holding this is drawn, to stay: the page takes the
    /// mouse only while the pointer is not over it.
    pub(crate) fn capture_card(&self, radius: i32) -> impl IntoElement {
        capture(self.card.clone(), radius)
    }

    #[cfg(any(target_os = "macos", target_os = "windows"))]
    pub(crate) fn card(&self) -> Option<OverlayRect> {
        self.card.get()
    }

    /// The page's cutout, for what draws over the page from outside the window's own tree.
    pub(crate) fn overlay_cell(&self) -> Rc<Cell<Option<OverlayRect>>> {
        self.overlay.clone()
    }

    pub(crate) fn clear_overlay(&self) {
        self.overlay.set(None);
    }

    /// The corner each page of a split view gives up, by the tab: what the engine cuts out of the
    /// page's window for the chip that stands there.
    #[cfg(target_os = "macos")]
    pub(crate) fn notches(&self) -> Vec<(TabId, Notch)> {
        let cuts = self.split_notches.get();
        self.split_bounds
            .get()
            .into_iter()
            .zip(cuts)
            .filter_map(|((tab, _), cut)| Some((tab?, cut?)))
            .collect()
    }

    #[cfg(any(target_os = "macos", target_os = "windows"))]
    pub(crate) fn overlay(&self) -> Option<OverlayRect> {
        self.overlay.get()
    }

    /// The page itself, without the tools that may be docked beside it (`render`).
    fn render_page(
        &self,
        browser: &BrowserWindow,
        page_width: f32,
        palette: crate::lively::Palette,
        window: &Window,
        cx: &Context<BrowserWindow>,
    ) -> impl IntoElement {
        // The card says where it is as it is drawn; a layout without it has none.
        self.card.set(None);
        if let Some((left, right)) = browser.tabs.active_split() {
            return self
                .render_split(browser, left, right, page_width, palette, window, cx)
                .into_any_element();
        }
        self.split_bounds.set(Default::default());
        self.split_notches.set(Default::default());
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
            .min_w_0()
            .rounded(design_tokens::pane::RADIUS)
            .overflow_hidden()
            .shadow(design_tokens::shadow(
                design_tokens::Tokens::of(palette.dark).pane_edge,
            ))
            .bg(rgb(palette.surface))
            .key_context("Page")
            .track_focus(&browser.page_focus)
            .child(area);
        if browser.shows_start_page() {
            root = root
                .child(start_page::render(browser, page_width, palette, window, cx))
                .on_mouse_down(
                    gpui::MouseButton::Right,
                    cx.listener(|view, event: &gpui::MouseDownEvent, window, cx| {
                        view.show_context(
                            crate::chrome::popup::Popup::StartPage,
                            event.position,
                            window,
                            cx,
                        );
                    }),
                );
            if browser.sidebar.working() {
                root = root.child(div().absolute().bottom(px(16.)).right(px(16.)).child(
                    crate::icons::icon("agent-cursor", 26., crate::lively::ACCENT),
                ));
            }
        } else if let Some(shown) = browser.native_settings() {
            root = root.child(native_settings::render(browser, shown, window, cx));
        }
        if let Some(error) = &browser.error
            && !browser.shows_start_page()
        {
            root = root.child(div().p_5().text_color(rgb(0x96322c)).child(error.clone()));
        }
        if let Some(tab) = browser.tabs.active()
            && let Some(reason) = tab.renderer_exit
        {
            root = root.child(renderer_exit_page(tab.id, reason, palette, cx));
        }
        root = root.children(browser.default_browser_card(palette, cx));
        #[cfg(target_os = "linux")]
        let root = if browser.shows_native_page() || browser.shows_renderer_exit_page() {
            root
        } else {
            self.bind_input(root, None, cx)
        };
        root.into_any_element()
    }
}

/// Lets the user reload the page after the renderer's process has ended.
fn renderer_exit_page(
    id: TabId,
    reason: RendererExit,
    palette: Palette,
    cx: &Context<BrowserWindow>,
) -> Div {
    renderer_exit_content(id, reason, palette, cx).bg(rgb(palette.plate))
}

/// What `renderer_exit_page` says, on no fill of its own: for a pane that draws the fill itself
/// (`split::pane::notched`).
fn renderer_exit_content(
    id: TabId,
    reason: RendererExit,
    palette: Palette,
    cx: &Context<BrowserWindow>,
) -> Div {
    let title = match reason {
        RendererExit::Crash => t("This page stopped working"),
        RendererExit::MemoryEviction => t("This tab was unloaded to save memory"),
    };
    div()
        .absolute()
        .size_full()
        .flex()
        .flex_col()
        .items_center()
        .justify_center()
        .gap(px(12.))
        .child(icon("warning", 40., palette.muted))
        .child(
            div()
                .text_size(px(18.))
                .font_weight(FontWeight::SEMIBOLD)
                .text_color(rgb(palette.ink))
                .child(title),
        )
        .when(reason == RendererExit::Crash, |page| {
            page.child(
                div()
                    .text_size(px(13.))
                    .text_color(rgb(palette.muted))
                    .child(t(
                        "Its process ended unexpectedly. Other tabs are not affected.",
                    )),
            )
        })
        .child(
            div()
                .id(("renderer-reload", id.value()))
                .mt(px(6.))
                .h(px(32.))
                .px(px(14.))
                .flex()
                .items_center()
                .gap(px(8.))
                .rounded(px(9.))
                .border_1()
                .border_color(rgb(palette.line))
                .bg(rgb(palette.surface))
                .text_color(rgb(palette.ink))
                .cursor_pointer()
                .child(icon("reload", 14., palette.ink))
                .child(t("Reload"))
                .on_click(cx.listener(move |view, _, window, cx| {
                    view.reload_terminated_renderer(id);
                    if view.tabs.active().is_some_and(|tab| tab.id == id) {
                        view.focus_page(window);
                    }
                    cx.notify();
                })),
        )
}
