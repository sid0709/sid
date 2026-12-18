//! The strip across the top, as the canvas draws it: the window's buttons, the button of the tab
//! actions, the spaces, then the tabs, which stand on the strip's bottom edge, and the button for a
//! new tab. The part of the strip that is not a tab moves the window.

mod groups;
mod spaces;
mod tab;

use browser_core::TabId;
use design_tokens::{Fills, Tokens, strip};
use gpui::{
    AnyElement, Context, Div, MouseButton, ScrollHandle, Window, div, point, prelude::*, px,
};

use crate::{
    chrome::{drag_region, plain, popup::Popup, window_inset},
    hint::hint,
    icons::icon,
    lively::Palette,
    locale::t,
    window::BrowserWindow,
};

use super::VisualTab;
use groups::Item;
use tab::{Place, Run};

/// How tall the strip is where the window's buttons do not decide it.
const DEFAULT_HEIGHT: f32 = 46.;

/// How tall the strip across the top is. On a Mac the window's buttons sit where the system puts
/// them, as low in the title bar as they go, and that is a little lower than the middle of a
/// 44 px strip: the buttons, the spaces and the tabs did not share one line. The strip is made as
/// tall as it takes for its middle to be the buttons' middle, with its parts centered in it, so
/// that all of them line up. Elsewhere it has the height of the canvas's.
pub(crate) fn horizontal_height() -> f32 {
    height_for(crate::app::window_buttons::center())
}

fn height_for(buttons_center: Option<f32>) -> f32 {
    buttons_center.map_or(DEFAULT_HEIGHT, |center| {
        (2. * center).round().clamp(40., 56.)
    })
}

/// Between the parts of the strip's row.
const GAP: f32 = 6.;
/// Between two tabs.
const TAB_GAP: f32 = 2.;
/// What the tabs' scroll area keeps free at each end: room for the flares of the first tab and of
/// the last.
const STRIP_PADDING: f32 = 12.;
const PIN_WIDTH: f32 = 44.;
const MIN_TAB_WIDTH: f32 = 36.;
/// The narrowest the active tab gets, however many tabs share the strip. It is wide enough for
/// the title beside the ×, so the tab you are on can always be told by its name.
const MIN_ACTIVE_WIDTH: f32 = 120.;
const MAX_TAB_WIDTH: f32 = 216.;
const NEW_TAB_BUTTON: f32 = 32.;
/// The strip's end, which moves the window, is never narrower than this.
const DRAG_WIDTH: f32 = 24.;
const TRAILING_INSET: f32 = 8.;
/// Before the first part where the window has no buttons of its own.
const LEADING_INSET: f32 = 10.;

/// Where the strip's parts stand: how far in the tabs' scroll area starts, and the most it can
/// take. Before it there are the window's buttons, the tab actions, the spaces and a divider; after
/// it the button for a new tab and the strip's end.
struct Row {
    scrolls_from: f32,
    limit: f32,
}

fn row(width: f32, leading: f32, spaces_width: f32) -> Row {
    let actions: f32 = strip::ACTIONS_BUTTON.into();
    let scrolls_from =
        leading + GAP + actions + GAP + spaces_width + GAP + groups::DIVIDER_ROOM + GAP;
    let after = GAP + NEW_TAB_BUTTON + GAP + DRAG_WIDTH + TRAILING_INSET;
    Row {
        scrolls_from,
        limit: (width - scrolls_from - after).max(0.),
    }
}

pub(crate) fn horizontal(
    browser: &mut BrowserWindow,
    width: f32,
    palette: Palette,
    window: &Window,
    cx: &Context<BrowserWindow>,
) -> Div {
    let inset = window_inset(window);
    let leading = if inset > 0. { inset } else { LEADING_INSET };
    let names = spaces::shows_names(width);
    let spaces_width = spaces::width(browser, names);
    let Row {
        scrolls_from,
        limit,
    } = row(width, leading, spaces_width);
    let (pinned, pages): (Vec<_>, Vec<_>) = browser
        .tab_transitions
        .iter()
        .partition(|slot| slot.tab.pinned);
    // A group is one run of tabs behind a label of its own color; a collapsed one shows its label
    // (and the tab in front, when it is one of its tabs).
    let items = groups::layout(&pinned, &pages, &browser.tabs);
    let rooms: f32 = items.iter().map(Item::room).sum();
    let slots: Vec<&VisualTab> = items.iter().filter_map(Item::tab).collect();
    let (_, tabs_content, widths) = measure(slots.iter().copied(), (limit - rooms).max(0.));
    let content = tabs_content + rooms;
    let viewport = content.min(limit);
    let mut start = 0.;
    let mut sizes = widths.iter().copied();
    let mut selected = None;
    for item in &items {
        match item {
            Item::Group(_) | Item::Divider => start += item.room(),
            Item::Tab(slot) => {
                let (width, gap) = sizes.next().unwrap_or_default();
                if !slot.closing && slot.selected {
                    selected = Some((slot.tab.id, start, start + width));
                }
                start += width + gap;
            }
        }
    }
    browser
        .horizontal_tab_scroll
        .reveal(selected, viewport, content);

    let show_ring = browser.profile.preferences.performance.show_inactive_ring;
    let tabs: Vec<AnyElement> = {
        let shown: &BrowserWindow = browser;
        let mut sizes = widths.into_iter();
        items
            .iter()
            .enumerate()
            .map(|(index, item)| match item {
                Item::Group(label) => groups::render(label, palette.dark, cx).into_any_element(),
                Item::Divider => divider(palette).into_any_element(),
                Item::Tab(slot) => {
                    let (width, gap) = sizes.next().unwrap_or_default();
                    tab::render(
                        slot,
                        shown,
                        show_ring,
                        width,
                        place(&items, index),
                        palette,
                        cx,
                    )
                    .mr(px(gap))
                    .into_any_element()
                }
            })
            .collect()
    };
    let (fills, tokens) = (Fills::of(palette.dark), Tokens::of(palette.dark));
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
        .child(drag_region(leading))
        .child(super::actions::tab_actions(browser, palette, cx))
        .child(spaces::group(browser, names, palette, cx))
        .child(divider(palette))
        .child(
            div()
                .id("horizontal-tabs")
                .h_full()
                .w(px(viewport))
                .flex_none()
                .flex()
                // The tabs stand on the strip's bottom edge.
                .items_end()
                .px(px(STRIP_PADDING))
                .overflow_x_scroll()
                .track_scroll(&browser.horizontal_tab_scroll.handle)
                .children(tabs),
        )
        .child(
            div()
                .id("plus")
                .flex_none()
                .size(px(NEW_TAB_BUTTON))
                .mt(px(4.))
                .flex()
                .items_center()
                .justify_center()
                .rounded(px(10.))
                .cursor_pointer()
                .hover(move |style| style.bg(fills.ghost))
                .child(icon("plus", 17., plain(tokens.ink_icon)))
                .tooltip(hint(
                    t("New Tab"),
                    browser.viewport.overlay_cell(),
                    palette.dark,
                ))
                .on_click(cx.listener(|view, _, window, cx| view.request_new_tab(window, cx))),
        )
        .child(drag_region(DRAG_WIDTH).flex_grow())
}

/// Where the tab at `index` of the strip stands among its neighbours.
fn place(items: &[Item<'_>], index: usize) -> Place {
    let Item::Tab(slot) = &items[index] else {
        return Place::default();
    };
    let before = index.checked_sub(1).map(|before| &items[before]);
    let after = items.get(index + 1);
    Place {
        tick: matches!(before, Some(Item::Tab(previous)) if !previous.selected),
        run: slot.tab.group.as_deref().map(|name| Run {
            color: slot.tab.group_color,
            last: !matches!(
                after,
                Some(Item::Tab(next)) if next.tab.group.as_deref() == Some(name)
            ),
        }),
    }
}

/// The short line between two parts of the strip, with 4 px each side.
fn divider(palette: Palette) -> Div {
    div()
        .flex_none()
        .h_full()
        .w(px(groups::DIVIDER_ROOM))
        .flex()
        .items_center()
        .justify_center()
        .child(
            div()
                .w(px(1.))
                .h(px(18.))
                .bg(Fills::of(palette.dark).divider),
        )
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
    let all_gaps = (pinned + pages - 1.).max(0.) * TAB_GAP;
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
            let gap = (TAB_GAP * slot.extent).min(gaps_left);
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
        // (The sum of the widths is the room to the last digit of a float.)
        assert!(content <= 1200.001, "the strip fits without scrolling");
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
