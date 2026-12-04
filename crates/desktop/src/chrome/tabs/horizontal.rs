mod tab;

use browser_core::{Tab, TabId};
use gpui::{Context, Div, MouseButton, ScrollHandle, Window, div, point, prelude::*, px};

use crate::{
    chrome::{drag_region, popup::Popup, window_inset},
    lively::Palette,
    toolbar::chrome_button,
    window::BrowserWindow,
};

use super::workspace_badge;

pub(crate) const HORIZONTAL_HEIGHT: f32 = 44.;

const GAP: f32 = 4.;
const STRIP_PADDING: f32 = 4.;
const RAIL_BUTTON: f32 = 28.;
const WORKSPACE_BADGE: f32 = 20.;
const NEW_TAB_BUTTON: f32 = 30.;
const DRAG_WIDTH: f32 = 16.;
const TRAILING_INSET: f32 = 10.;
const PIN_WIDTH: f32 = 34.;
const MIN_TAB_WIDTH: f32 = 64.;
const MAX_TAB_WIDTH: f32 = 216.;

pub(crate) fn horizontal(
    browser: &mut BrowserWindow,
    width: f32,
    palette: Palette,
    window: &Window,
    cx: &Context<BrowserWindow>,
) -> Div {
    let inset = window_inset(window);
    let (pinned, pages): (Vec<_>, Vec<_>) = browser.tabs.visible().partition(|tab| tab.pinned);
    let layout = StripLayout::new(width, inset, pinned.len(), pages.len());
    let active = browser.tabs.active().map(|tab| tab.id);
    let tabs = pinned.into_iter().chain(pages);
    let selected = tabs
        .clone()
        .position(|tab| Some(tab.id) == active)
        .zip(active);
    browser.horizontal_tab_scroll.reveal(selected, layout);

    div()
        .h(px(HORIZONTAL_HEIGHT))
        .w_full()
        .flex_none()
        .flex()
        .items_center()
        .gap(px(GAP))
        .pr(px(TRAILING_INSET))
        .on_mouse_down(
            MouseButton::Right,
            cx.listener(|view, event: &gpui::MouseDownEvent, window, cx| {
                view.show_context(Popup::TabBar, event.position, window, cx);
            }),
        )
        .child(drag_region(inset))
        .child(
            chrome_button("rail", RAIL_BUTTON, palette, true)
                .on_click(cx.listener(|view, _, _, cx| view.toggle_rail(cx))),
        )
        .child(workspace_badge(browser.tabs.workspace(), WORKSPACE_BADGE))
        .child(strip(
            tabs,
            layout,
            active,
            browser.profile.preferences.performance.show_inactive_ring,
            &browser.horizontal_tab_scroll.handle,
            palette,
            cx,
        ))
        .child(
            chrome_button("plus", NEW_TAB_BUTTON, palette, true)
                .on_click(cx.listener(|view, _, window, cx| view.request_new_tab(window, cx))),
        )
        .child(drag_region(DRAG_WIDTH).flex_grow())
}

fn strip<'a>(
    tabs: impl Iterator<Item = &'a Tab>,
    layout: StripLayout,
    active: Option<TabId>,
    show_ring: bool,
    scroll: &ScrollHandle,
    palette: Palette,
    cx: &Context<BrowserWindow>,
) -> impl IntoElement {
    div()
        .id("horizontal-tabs")
        .h_full()
        .w(px(layout.viewport_width))
        .flex_none()
        .flex()
        .items_center()
        .gap(px(GAP))
        .px(px(STRIP_PADDING))
        .overflow_x_scroll()
        .track_scroll(scroll)
        .children(tabs.map(|tab| {
            if tab.pinned {
                tab::pinned(tab, active, PIN_WIDTH, palette, cx)
            } else {
                tab::page(tab, active, show_ring, layout.page_width, palette, cx)
            }
        }))
}

#[derive(Clone, Copy, PartialEq)]
struct StripLayout {
    pinned: usize,
    page_width: f32,
    viewport_width: f32,
    content_width: f32,
}

impl StripLayout {
    fn new(width: f32, inset: f32, pinned: usize, pages: usize) -> Self {
        let controls = inset + RAIL_BUTTON + WORKSPACE_BADGE + NEW_TAB_BUTTON + DRAG_WIDTH;
        let viewport_limit = (width - controls - GAP * 5. - TRAILING_INSET).max(0.);
        let gaps = (pinned + pages).saturating_sub(1) as f32 * GAP;
        let fixed_width = 2. * STRIP_PADDING + pinned as f32 * PIN_WIDTH + gaps;
        let page_width = ((viewport_limit - fixed_width) / pages.max(1) as f32)
            .floor()
            .clamp(MIN_TAB_WIDTH, MAX_TAB_WIDTH);
        let content_width = fixed_width + pages as f32 * page_width;
        Self {
            pinned,
            page_width,
            viewport_width: content_width.min(viewport_limit),
            content_width,
        }
    }

    fn tab_span(self, index: usize) -> (f32, f32) {
        if index < self.pinned {
            let start = index as f32 * (PIN_WIDTH + GAP);
            (start, start + PIN_WIDTH)
        } else {
            let start = self.pinned as f32 * (PIN_WIDTH + GAP)
                + (index - self.pinned) as f32 * (self.page_width + GAP);
            (start, start + self.page_width)
        }
    }
}

#[derive(Default)]
pub(crate) struct HorizontalTabScroll {
    handle: ScrollHandle,
    last_selection: Option<(usize, TabId, StripLayout)>,
}

impl HorizontalTabScroll {
    pub(crate) fn hide(&mut self) {
        self.last_selection = None;
    }

    fn reveal(&mut self, selected: Option<(usize, TabId)>, layout: StripLayout) {
        let Some((index, id)) = selected else {
            self.hide();
            return;
        };
        let selection = (index, id, layout);
        if self.last_selection.replace(selection) == Some(selection) {
            return;
        }

        let max_offset = layout.content_width - layout.viewport_width;
        let offset = (-self.handle.offset().x.to_f64() as f32).clamp(0., max_offset);
        let (start, end) = layout.tab_span(index);
        let visible_width = layout.viewport_width - 2. * STRIP_PADDING;
        let offset = if start < offset {
            start
        } else {
            offset.max(end - visible_width)
        };
        self.handle
            .set_offset(point(px(-offset.clamp(0., max_offset)), px(0.)));
    }
}
