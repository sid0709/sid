//! Developer Tools docked at the right of the page: how much of the page area they take, the
//! divider the person drags to change that, and what each tab remembers of it.
//!
//! The window is laid out here (the page, a divider, the tools) and the engine is told where the
//! tools go, as it is told where a split view's second page goes. The tools themselves are a
//! view of the engine's (`engine_cef::Engine::place_devtools`).

use std::{
    cell::{Cell, RefCell},
    collections::HashMap,
    rc::Rc,
};

use browser_core::TabId;
use engine_cef::{Engine, Viewport};
use gpui::{
    Context, Div, DragMoveEvent, IntoElement, Render, Window, canvas, div, prelude::*, px, rgb,
};

use crate::{lively::Palette, window::BrowserWindow};

use super::ViewportState;

/// The gap between the page and the tools, where the divider is.
pub(crate) const DIVIDER: f32 = 6.;
/// The share of the page area the tools take when they open.
const SHARE: f32 = 0.4;
/// The least the tools keep, and the least the page keeps beside them.
const MIN_TOOLS: f32 = 280.;
const MIN_PAGE: f32 = 320.;

/// The width the tools take of an area `total` wide (page, divider and tools together) when
/// they are asked for `wanted`: never below their least, nor so wide that the page falls under
/// its least. A narrow area gives the tools their least, or half of it when that is less.
pub(crate) fn clamp_width(total: f32, wanted: f32) -> f32 {
    let total = total.max(0.);
    let lowest = MIN_TOOLS.min(total / 2.);
    let highest = (total - DIVIDER - MIN_PAGE).max(lowest);
    if wanted.is_nan() {
        lowest
    } else {
        wanted.clamp(lowest, highest)
    }
}

/// The width the tools take when they open.
pub(crate) fn default_width(total: f32) -> f32 {
    clamp_width(total, (total * SHARE).round())
}

/// What each tab remembers of its tools, and where they were drawn last.
#[derive(Default)]
pub(crate) struct DevToolsLayout {
    widths: RefCell<HashMap<TabId, f32>>,
    bounds: Rc<Cell<Option<Viewport>>>,
}

impl DevToolsLayout {
    /// The width of a tab's tools in an area `total` wide: what the person last dragged them to
    /// (kept inside the limits as the window changes), or the share they open with.
    pub(crate) fn width_for(&self, tab: TabId, total: f32) -> f32 {
        match self.widths.borrow().get(&tab) {
            Some(&wanted) => clamp_width(total, wanted),
            None => default_width(total),
        }
    }

    /// Remembers the width a drag gave a tab's tools.
    pub(crate) fn set_width(&self, tab: TabId, total: f32, wanted: f32) {
        self.widths
            .borrow_mut()
            .insert(tab, clamp_width(total, wanted));
    }

    /// Forgets the tabs `open` does not know.
    pub(crate) fn retain(&self, open: impl Fn(TabId) -> bool) {
        self.widths.borrow_mut().retain(|tab, _| open(*tab));
    }
}

/// The divider while it is dragged. Nothing else is dragged with it.
struct DraggedDivider;

/// What follows the pointer in that drag: nothing to see.
struct NoPreview;

impl Render for NoPreview {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        div()
    }
}

/// The tools' region, `width` wide, drawn as the page's own region is.
fn tools_region(width: f32, palette: Palette) -> Div {
    div()
        .relative()
        .flex_none()
        .w(px(width))
        .min_h_0()
        .rounded(px(14.))
        .overflow_hidden()
        .border_1()
        .border_color(rgb(palette.line))
        .bg(rgb(palette.plate))
}

/// The page's region, the divider and the tools' region side by side.
fn dock_row(page: impl IntoElement, divider: impl IntoElement, tools: impl IntoElement) -> Div {
    div()
        .flex()
        .flex_1()
        .min_h_0()
        .min_w_0()
        .child(page)
        .child(divider)
        .child(tools)
}

impl ViewportState {
    /// Where the tools were drawn last, while they are beside the page.
    pub(crate) fn devtools_bounds(&self) -> Option<Viewport> {
        self.devtools.bounds.get()
    }

    /// The tab whose tools are drawn beside its page now: the one in front, when the engine docks
    /// tools here, they are up, and the tab's page is the only one shown.
    pub(crate) fn docked_tab(browser: &BrowserWindow) -> Option<TabId> {
        let tab = browser.tabs.active()?;
        (Engine::devtools_docked()
            && !browser.full_agent
            && !browser.shows_start_page()
            && browser.tabs.active_split().is_none()
            && browser.engine.devtools_open(tab.id))
        .then_some(tab.id)
    }

    /// The page region, with the tools at its right when they are docked.
    pub(crate) fn render(
        &self,
        browser: &BrowserWindow,
        page_width: f32,
        palette: Palette,
        window: &Window,
        cx: &Context<BrowserWindow>,
    ) -> impl IntoElement {
        let page = self.render_page(browser, page_width, palette, window, cx);
        let Some(tab) = Self::docked_tab(browser) else {
            self.devtools.bounds.set(None);
            // A page with the screen has all of it: no side panel beside it.
            #[cfg(not(target_os = "macos"))]
            if browser.page_has_screen() {
                self.extension_panel_hidden();
                return page.into_any_element();
            }
            return self.with_extension_panel(
                browser,
                page.into_any_element(),
                page_width,
                palette,
                window,
                cx,
            );
        };
        // The tools take the place of an extension's side panel while they are docked.
        self.extension_panel_hidden();
        self.devtools
            .retain(|id| browser.tabs.iter().any(|open| open.id == id));
        let width = self.devtools.width_for(tab, page_width);
        let bounds = self.devtools.bounds.clone();
        let tools = canvas(
            move |area, window, _| {
                bounds.set(Some(Viewport {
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
        let divider = div()
            .id("devtools-divider")
            .flex_none()
            .w(px(DIVIDER))
            .cursor_col_resize()
            .hover(move |style| style.bg(rgb(palette.line)))
            .on_drag(DraggedDivider, |_, _, _, cx| cx.new(|_| NoPreview));
        dock_row(page, divider, tools_region(width, palette).child(tools))
            .on_drag_move(
                cx.listener(move |view, event: &DragMoveEvent<DraggedDivider>, _, cx| {
                    let total = event.bounds.size.width.to_f64() as f32;
                    let right = event.bounds.right().to_f64() as f32;
                    let pointer = event.event.position.x.to_f64() as f32;
                    // The divider's middle follows the pointer.
                    view.viewport
                        .devtools
                        .set_width(tab, total, right - pointer - DIVIDER / 2.);
                    cx.notify();
                }),
            )
            .into_any_element()
    }
}

#[cfg(test)]
mod tests {
    use gpui::{Bounds, Pixels, TestAppContext, VisualTestContext, point, size};

    use super::*;

    fn bounds(cx: &mut VisualTestContext, name: &'static str) -> Bounds<Pixels> {
        cx.debug_bounds(name)
            .unwrap_or_else(|| panic!("{name} was not drawn"))
    }

    fn near(actual: Pixels, expected: f32) -> bool {
        (f32::from(actual) - expected).abs() < 0.51
    }

    /// The row the window draws: the page takes what the tools and the divider leave, and the
    /// tools end at the right edge, whatever width they were given.
    #[test]
    fn the_page_the_divider_and_the_tools_fill_the_row() {
        for (total, tools) in [(1000., 400.), (1200., 480.), (800., 320.), (1000., 674.)] {
            let mut app = TestAppContext::single();
            let cx = app.add_empty_window();
            cx.draw(point(px(0.), px(0.)), size(px(total), px(500.)), |_, _| {
                let page = div().flex_1().min_w_0().debug_selector(|| "page".into());
                let divider = div()
                    .flex_none()
                    .w(px(DIVIDER))
                    .debug_selector(|| "divider".into());
                let region = tools_region(tools, crate::chrome::palette(true))
                    .debug_selector(|| "tools".into());
                div()
                    .w(px(total))
                    .h(px(500.))
                    .flex()
                    .flex_col()
                    .child(dock_row(page, divider, region))
            });
            let (page, divider, region) = (
                bounds(cx, "page"),
                bounds(cx, "divider"),
                bounds(cx, "tools"),
            );
            let which = format!("{total} px wide, tools {tools}: {page:?} {divider:?} {region:?}");
            assert!(near(region.size.width, tools), "{which}");
            assert!(
                near(region.right(), total),
                "tools at the right edge: {which}"
            );
            assert!(near(divider.size.width, DIVIDER), "{which}");
            assert!(near(divider.right(), total - tools), "{which}");
            assert!(near(page.left(), 0.), "{which}");
            assert!(near(page.right(), total - tools - DIVIDER), "{which}");
            for part in [page, divider, region] {
                assert!(near(part.size.height, 500.), "full height: {which}");
            }
        }
    }

    /// Two tabs' ids, as a window's tabs give them.
    fn two_tabs() -> (TabId, TabId) {
        let mut tabs = browser_core::Tabs::default();
        let first = tabs.open("https://one.example/".to_owned());
        let second = tabs.open("https://two.example/".to_owned());
        (first, second)
    }

    #[test]
    fn the_tools_open_at_about_two_fifths_of_the_area() {
        assert_eq!(default_width(1000.), 400.);
        assert_eq!(default_width(1500.), 600.);
        // A wide area still gives them two fifths.
        assert_eq!(default_width(3000.), 1200.);
    }

    #[test]
    fn the_tools_never_fall_under_their_least_or_take_the_page() {
        assert_eq!(clamp_width(1000., 10.), MIN_TOOLS);
        assert_eq!(clamp_width(1000., 5000.), 1000. - DIVIDER - MIN_PAGE);
        assert_eq!(clamp_width(1000., 500.), 500.);
        // The least of the tools is also the width a drag can reach in a narrow window.
        assert_eq!(default_width(600.), MIN_TOOLS);
    }

    #[test]
    fn a_very_narrow_area_gives_the_tools_half_and_never_panics() {
        assert_eq!(clamp_width(300., 200.), 150.);
        assert_eq!(clamp_width(0., 200.), 0.);
        assert_eq!(clamp_width(-5., 200.), 0.);
        assert_eq!(clamp_width(1000., f32::NAN), MIN_TOOLS);
        assert_eq!(
            clamp_width(1000., f32::INFINITY),
            1000. - DIVIDER - MIN_PAGE
        );
    }

    #[test]
    fn every_width_leaves_room_for_the_divider_and_the_page_when_there_is_room() {
        for total in [700., 800., 1024., 1440., 1920., 3440.] {
            for wanted in [0., 100., 280., 400., 900., 5000.] {
                let width = clamp_width(total, wanted);
                assert!(width >= MIN_TOOLS, "{total} {wanted}");
                assert!(total - DIVIDER - width >= MIN_PAGE, "{total} {wanted}");
            }
        }
    }

    #[test]
    fn each_tab_keeps_its_own_width_and_the_window_may_change_it() {
        let layout = DevToolsLayout::default();
        let (first, second) = two_tabs();
        assert_eq!(layout.width_for(first, 1000.), 400.);
        layout.set_width(first, 1000., 520.);
        assert_eq!(layout.width_for(first, 1000.), 520.);
        // Another tab has its own, the share it opened with.
        assert_eq!(layout.width_for(second, 1000.), 400.);
        // A smaller window keeps the page its least; a larger one gives the wish back.
        assert_eq!(layout.width_for(first, 700.), 700. - DIVIDER - MIN_PAGE);
        assert_eq!(layout.width_for(first, 1400.), 520.);
        // A drag past the limits is kept inside them.
        layout.set_width(second, 1000., 9000.);
        assert_eq!(layout.width_for(second, 1000.), 1000. - DIVIDER - MIN_PAGE);
    }

    #[test]
    fn a_closed_tab_is_forgotten() {
        let layout = DevToolsLayout::default();
        let (first, second) = two_tabs();
        layout.set_width(first, 1000., 500.);
        layout.set_width(second, 1000., 600.);
        layout.retain(|tab| tab == second);
        assert_eq!(layout.width_for(first, 1000.), 400.);
        assert_eq!(layout.width_for(second, 1000.), 600.);
    }
}
