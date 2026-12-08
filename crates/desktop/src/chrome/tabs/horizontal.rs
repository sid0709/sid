mod tab;

use browser_core::TabId;
use gpui::{Context, Div, MouseButton, ScrollHandle, Window, div, point, prelude::*, px};

use crate::{
    chrome::{drag_region, popup::Popup, window_inset},
    lively::Palette,
    toolbar::chrome_button,
    window::BrowserWindow,
};

use super::{VisualTab, workspace_badge};

/// How tall the strip is where the window's buttons do not decide it.
const DEFAULT_HEIGHT: f32 = 44.;

/// How tall the strip across the top is. On a Mac the window's buttons sit where the system puts
/// them, as low in the title bar as they go, and that is a little lower than the middle of a 44 px
/// strip: the buttons, the workspace's badge and the tabs did not share one line. The strip is
/// made as tall as it takes for its middle to be the buttons' middle, with its parts centered in
/// it, so that all of them line up. Elsewhere it has the height it always had.
pub(crate) fn horizontal_height() -> f32 {
    height_for(crate::app::window_buttons::center())
}

fn height_for(buttons_center: Option<f32>) -> f32 {
    buttons_center.map_or(DEFAULT_HEIGHT, |center| {
        (2. * center).round().clamp(40., 56.)
    })
}

const GAP: f32 = 4.;
const STRIP_PADDING: f32 = 2.;
const WORKSPACE_BADGE: f32 = 20.;
const NEW_TAB_BUTTON: f32 = 30.;
const DRAG_WIDTH: f32 = 24.;
const TRAILING_INSET: f32 = 14.;
const PIN_WIDTH: f32 = 34.;
const MIN_TAB_WIDTH: f32 = 36.;
/// The narrowest the active tab gets, however many tabs share the strip. It is wide enough for
/// the title beside the ×, so the tab you are on can always be told by its name.
const MIN_ACTIVE_WIDTH: f32 = 112.;
const MAX_TAB_WIDTH: f32 = 216.;

pub(crate) fn horizontal(
    browser: &mut BrowserWindow,
    width: f32,
    palette: Palette,
    window: &Window,
    cx: &Context<BrowserWindow>,
) -> Div {
    let inset = window_inset(window);
    let (pinned, pages): (Vec<_>, Vec<_>) = browser
        .tab_transitions
        .iter()
        .partition(|slot| slot.tab.pinned);
    let controls = inset + WORKSPACE_BADGE + NEW_TAB_BUTTON + DRAG_WIDTH;
    let limit = (width - controls - GAP * 4. - TRAILING_INSET).max(0.);
    let slots = pinned.into_iter().chain(pages);
    let (viewport, content, widths) = measure(slots.clone(), limit);
    let mut start = 0.;
    let selected = slots
        .clone()
        .zip(widths.iter().copied())
        .find_map(|(slot, (width, gap))| {
            let left = start;
            start += width + gap;
            (!slot.closing && slot.selected).then_some((slot.tab.id, left, left + width))
        });
    browser
        .horizontal_tab_scroll
        .reveal(selected, viewport, content);

    let show_ring = browser.profile.preferences.performance.show_inactive_ring;
    // Where the tabs scroll, for a tab held at its ends to scroll them: after the window's buttons
    // and the workspace's badge, each with its gap. The strip has no button for the sidebar: it
    // has no sidebar to narrow, and the sidebar's own button lives in the sidebar.
    let scrolls_from = inset + WORKSPACE_BADGE + 2. * GAP;
    div()
        .relative()
        .h(px(horizontal_height()))
        .w_full()
        .flex_none()
        .flex()
        .items_center()
        .gap(px(GAP))
        .pr(px(TRAILING_INSET))
        .child(browser.tab_drag.rects.strip_across().absolute().size_full())
        .child(
            browser
                .tab_drag
                .rects
                .viewport()
                .absolute()
                .left(px(scrolls_from))
                .w(px(viewport))
                .h_full(),
        )
        .on_mouse_down(
            MouseButton::Right,
            cx.listener(|view, event: &gpui::MouseDownEvent, window, cx| {
                view.show_context(Popup::TabBar, event.position, window, cx);
            }),
        )
        .child(drag_region(inset))
        .child(
            div()
                .id("tab-workspaces")
                .cursor_pointer()
                .child(workspace_badge(browser.tabs.workspace(), WORKSPACE_BADGE))
                .child(browser.popup_openers.mark(Popup::Workspaces))
                .on_click(cx.listener(|view, _, window, cx| {
                    view.toggle_popup(Popup::Workspaces, window, cx)
                })),
        )
        .child(
            div()
                .id("horizontal-tabs")
                .h_full()
                .w(px(viewport))
                .flex_none()
                .flex()
                .items_center()
                .px(px(STRIP_PADDING))
                .overflow_x_scroll()
                .track_scroll(&browser.horizontal_tab_scroll.handle)
                .children(slots.zip(widths).map(|(slot, (width, gap))| {
                    tab::render(slot, browser, show_ring, width, palette, cx).mr(px(gap))
                })),
        )
        .child(
            chrome_button("plus", NEW_TAB_BUTTON, palette, true)
                .on_click(cx.listener(|view, _, window, cx| view.request_new_tab(window, cx))),
        )
        .child(drag_region(DRAG_WIDTH).flex_grow())
}

fn measure<'a>(
    slots: impl Iterator<Item = &'a VisualTab> + Clone,
    limit: f32,
) -> (f32, f32, Vec<(f32, f32)>) {
    let (pinned, pages, selected) =
        slots
            .clone()
            .fold((0., 0., 0.), |(pinned, pages, selected), slot| {
                if slot.tab.pinned {
                    (pinned + slot.extent, pages, selected)
                } else {
                    (
                        pinned,
                        pages + slot.extent,
                        selected + if slot.selected { slot.extent } else { 0. },
                    )
                }
            });
    let all_gaps = (pinned + pages - 1.).max(0.) * GAP;
    let available = limit - 2. * STRIP_PADDING - all_gaps - pinned * PIN_WIDTH;
    let page_width = if available < pages * MIN_ACTIVE_WIDTH {
        ((available - selected * MIN_ACTIVE_WIDTH) / (pages - selected).max(1.)).max(MIN_TAB_WIDTH)
    } else {
        (available / pages.max(1.)).clamp(MIN_TAB_WIDTH, MAX_TAB_WIDTH)
    };

    let mut gaps_left = all_gaps;
    let widths: Vec<_> = slots
        .map(|slot| {
            let base = if slot.tab.pinned {
                PIN_WIDTH
            } else if slot.selected {
                page_width.max(MIN_ACTIVE_WIDTH)
            } else {
                page_width
            };
            let gap = (GAP * slot.extent).min(gaps_left);
            gaps_left -= gap;
            (base * slot.extent, gap)
        })
        .collect();
    let content = 2. * STRIP_PADDING + widths.iter().map(|(width, gap)| width + gap).sum::<f32>();
    (content.min(limit), content, widths)
}

#[derive(Default)]
pub(crate) struct HorizontalTabScroll {
    handle: ScrollHandle,
    last_selection: Option<(TabId, f32, f32, f32, f32)>,
}

impl HorizontalTabScroll {
    pub(crate) fn hide(&mut self) {
        self.last_selection = None;
    }

    /// Scrolls the strip by `delta` px, towards its end when positive. Returns whether it moved.
    pub(crate) fn scroll_by(&mut self, delta: f32) -> bool {
        let furthest = f32::from(self.handle.max_offset().width).max(0.);
        let offset = -f32::from(self.handle.offset().x);
        let next = (offset + delta).clamp(0., furthest);
        if (next - offset).abs() < 0.01 {
            return false;
        }
        self.handle.set_offset(point(px(-next), px(0.)));
        true
    }

    fn reveal(&mut self, selected: Option<(TabId, f32, f32)>, viewport: f32, content: f32) {
        let Some((id, start, end)) = selected else {
            self.hide();
            return;
        };
        let selection = (id, start, end, viewport, content);
        if self.last_selection.replace(selection) == Some(selection) {
            return;
        }
        let max_offset = content - viewport;
        let offset = (-self.handle.offset().x.to_f64() as f32).clamp(0., max_offset);
        let visible = (viewport - 2. * STRIP_PADDING).max(0.);
        let offset = if start < offset {
            start
        } else {
            offset.max(end - visible)
        };
        self.handle
            .set_offset(point(px(-offset.clamp(0., max_offset)), px(0.)));
    }
}

#[cfg(test)]
mod tests {
    use browser_core::Tabs;

    use super::{DEFAULT_HEIGHT, MIN_ACTIVE_WIDTH, height_for, measure, tab::Fit};
    use crate::chrome::tabs::TabTransitions;

    /// The width `measure` gives each tab of a strip of `count` tabs, the last of them active, in
    /// `limit` px, and the width of the whole strip.
    fn strip(count: usize, limit: f32) -> (Vec<f32>, f32) {
        let mut tabs = Tabs::default();
        for index in 0..count {
            tabs.open(format!("https://example.com/{index}"));
        }
        let mut transitions = TabTransitions::default();
        transitions.sync(&tabs);
        let slots: Vec<_> = transitions.iter().collect();
        let (_, content, widths) = measure(slots.iter().copied(), limit);
        (
            widths.into_iter().map(|(width, _)| width).collect(),
            content,
        )
    }

    /// The strip's middle is the window buttons' middle, whatever the system makes of them, so the
    /// buttons, the badge and the tabs, which all center in the strip, share one line.
    #[test]
    fn the_strip_is_centered_on_the_window_buttons() {
        for center in [21., 22., 24., 25., 26., 28.] {
            let height = height_for(Some(center));
            assert!((height / 2. - center).abs() <= 0.5, "{center} -> {height}");
        }
        // Without buttons to line up with, and with absurd answers, it keeps to sane heights.
        assert_eq!(height_for(None), DEFAULT_HEIGHT);
        assert_eq!(height_for(Some(5.)), 40.);
        assert_eq!(height_for(Some(90.)), 56.);
    }

    const ACTIVE: Fit = Fit {
        close: true,
        title: true,
    };

    /// Sixteen tabs in a window about 1,300 px wide, as in the screenshot that showed the problem:
    /// the active tab had no title, and its × sat in the middle of the tab.
    #[test]
    fn a_crowded_strip_still_gives_the_active_tab_its_title_and_close_button() {
        let (widths, content) = strip(16, 1200.);
        let (active, others) = widths.split_last().unwrap();
        assert!(*active >= MIN_ACTIVE_WIDTH, "{active} px");
        assert_eq!(Fit::of(*active, true, false), ACTIVE);
        for &width in others {
            assert!(width < *active, "{width} px");
            // The others keep what they had: a title, and a × only when there is room to spare.
            let fit = Fit {
                close: false,
                title: true,
            };
            assert_eq!(Fit::of(width, false, false), fit, "{width} px");
        }
        assert!(content <= 1200., "the strip fits without scrolling");
    }

    #[test]
    fn however_many_tabs_are_open_the_active_tab_keeps_its_title_and_close_button() {
        for count in [1, 2, 5, 16, 40, 100] {
            for limit in [200., 600., 1200., 2400.] {
                let (widths, _) = strip(count, limit);
                let active = *widths.last().unwrap();
                let which = format!("{count} tabs in {limit} px: {active} px");
                assert!(active >= MIN_ACTIVE_WIDTH, "{which}");
                assert_eq!(Fit::of(active, true, false), ACTIVE, "{which}");
            }
        }
    }
}
