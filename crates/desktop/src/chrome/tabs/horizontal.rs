//! The strip across the top, as the canvas draws it: the window's buttons, the button of the tab
//! actions, the spaces, the zone of the pinned tabs, then the other tabs, which stand on the
//! strip's bottom edge, and the button for a new tab. The part of the strip that is not a tab moves
//! the window.

mod groups;
mod layout;
mod pair;
mod spaces;
mod tab;

use browser_core::TabId;
use design_tokens::{Fills, Tokens, strip};
use gpui::{
    AnyElement, Context, Div, MouseButton, ScrollHandle, Stateful, Window, div, point, prelude::*,
    px,
};

use crate::{
    chrome::{drag_handle, drag_region, flip::Key, plain, popup::Popup, window_inset},
    hint::hint,
    icons::icon,
    lively::Palette,
    locale::t,
    window::BrowserWindow,
};

use super::VisualTab;
use groups::Item;
use layout::{
    DRAG_WIDTH, GAP, LEADING_INSET, MIN_ACTIVE_WIDTH, NEW_TAB_BUTTON, NEW_TAB_MARGIN_TOP,
    NEW_TAB_PULL, Row, STRIP_PADDING, Span, TRAILING_INSET, ZONE_PADDING, measure, row,
};
use tab::{Place, Run};

/// How tall the strip across the top is: the canvas's 50 px (the `header`: 4 px of the frame, then
/// the row of 46 px where the spaces, the tabs and the buttons stand), whatever the system makes of
/// the window's buttons.
pub(crate) fn horizontal_height() -> f32 {
    strip::HEIGHT.into()
}

/// The height of a row whose middle is the middle of the strip's row, which the window's buttons
/// are put in the middle of (`window_buttons::position_in`) as far as the title bar lets them go.
pub(crate) fn lights_row() -> f32 {
    2. * (f32::from(strip::PAD_TOP) + (horizontal_height() - f32::from(strip::PAD_TOP)) / 2.)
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
    let names = spaces::shows_names(browser, width, leading);
    let spaces_width = spaces::width(browser, names);
    let (pinned, pages): (Vec<_>, Vec<_>) = browser
        .tab_transitions
        .iter()
        .partition(|slot| slot.tab.pinned);
    // The pinned tabs stand in a zone of their own before the others, which does not scroll.
    let (_, zone_content, zone_widths) = measure(
        pinned.iter().copied().map(Span::of),
        f32::INFINITY,
        ZONE_PADDING,
    );
    let Row {
        pinned: zone,
        scrolls_from,
        limit,
    } = row(
        width,
        leading,
        spaces_width,
        if pinned.is_empty() { 0. } else { zone_content },
    );
    let pinned_items: Vec<Item<'_>> = pinned.iter().map(|slot| Item::Tab(slot)).collect();
    // A group is one run of tabs behind a label of its own color; a collapsed one shows its label
    // (and the tab in front, when it is one of its tabs).
    let items = groups::layout(&pages, &browser.tabs);
    let rooms: f32 = items.iter().map(Item::room).sum();
    let spans: Vec<Span> = items.iter().filter_map(Item::span).collect();
    let (_, tabs_content, widths) = measure(
        spans.iter().copied(),
        (limit - rooms).max(0.),
        STRIP_PADDING,
    );
    let content = tabs_content + rooms;
    let viewport = content.min(limit);
    let mut start = 0.;
    let mut sizes = widths.iter().copied();
    let mut selected = None;
    for item in &items {
        match item {
            Item::Group(_) | Item::Tail => start += item.room(),
            Item::Tab(slot) => {
                let (width, gap) = sizes.next().unwrap_or_default();
                if !slot.closing && slot.selected {
                    selected = Some((slot.tab.id, start, start + width));
                }
                start += width + gap;
            }
            Item::Pair(left, right) => {
                let (width, gap) = sizes.next().unwrap_or_default();
                if let Some(front) = [left, right].into_iter().find(|slot| slot.selected) {
                    selected = Some((front.tab.id, start, start + width));
                }
                start += width + gap;
            }
        }
    }
    browser
        .horizontal_tab_scroll
        .reveal(selected, viewport, content);

    let show_ring = browser.profile.preferences.performance.show_inactive_ring;
    let (pinned_tabs, tabs) = {
        let shown: &BrowserWindow = browser;
        let draw = |items: &[Item<'_>], widths: Vec<(f32, f32)>| -> Vec<AnyElement> {
            let mut sizes = widths.into_iter();
            items
                .iter()
                .enumerate()
                .map(|(index, item)| match item {
                    Item::Group(label) => {
                        let onto = shown.tab_drag.onto_mark
                            == Some(crate::window::tab_drag::maths::Onto::Group(
                                label.name.clone(),
                            ));
                        shown.flip.part(
                            Key::group(&label.name),
                            groups::render(label, &shown.tab_drag.rects, onto, palette.dark, cx),
                        )
                    }
                    Item::Tail => div()
                        .flex_none()
                        .h_full()
                        .w(px(groups::TAIL_ROOM))
                        .into_any_element(),
                    Item::Tab(slot) => {
                        let (width, gap) = sizes.next().unwrap_or_default();
                        shown.flip.part_from(
                            Key::Tab(slot.tab.id),
                            slot.tab.group.as_deref().map(Key::group),
                            tab::render(
                                slot,
                                shown,
                                show_ring,
                                width,
                                place(items, index),
                                palette,
                                cx,
                            )
                            .mr(px(gap)),
                        )
                    }
                    Item::Pair(left, right) => {
                        let (width, gap) = sizes.next().unwrap_or_default();
                        shown.flip.part_from(
                            Key::Tab(left.tab.id),
                            left.tab.group.as_deref().map(Key::group),
                            pair::render(
                                (left, right),
                                shown,
                                show_ring,
                                width,
                                place(items, index),
                                palette,
                                cx,
                            )
                            .mr(px(gap)),
                        )
                    }
                })
                .collect()
        };
        (draw(&pinned_items, zone_widths), draw(&items, widths))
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
        // The frame above the row, as the canvas leaves it.
        .pt(strip::PAD_TOP)
        .pr(px(TRAILING_INSET))
        .child(
            browser
                .tab_drag
                .rects
                .strip_across()
                .absolute()
                .top(px(0.))
                .left(px(0.))
                .size_full(),
        )
        .child(
            browser
                .tab_drag
                .rects
                .viewport()
                .absolute()
                .top(px(0.))
                .left(px(scrolls_from))
                .w(px(viewport))
                .h_full(),
        )
        // The frame above the row moves the window too, as the top of a title bar does.
        .child(
            drag_handle()
                .absolute()
                .top(px(0.))
                .left(px(0.))
                .w_full()
                .h(strip::PAD_TOP),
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
        .when(zone > 0., |row| {
            row.child(pinned_zone(pinned_tabs, zone, browser.flip.moving()))
                .child(divider(palette))
        })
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
                // While the tabs move in from the side, the strip shows them on their way.
                .when(!browser.flip.moving(), |strip| strip.overflow_x_scroll())
                .track_scroll(&browser.horizontal_tab_scroll.handle)
                .children(tabs),
        )
        .child(
            browser.flip.part(
                Key::NewTab,
                div()
                    .id("plus")
                    .flex_none()
                    .size(px(NEW_TAB_BUTTON))
                    .mt(px(NEW_TAB_MARGIN_TOP))
                    .ml(px(-NEW_TAB_PULL))
                    .flex()
                    .items_center()
                    .justify_center()
                    .rounded(strip::NEW_TAB_RADIUS)
                    .cursor_pointer()
                    .hover(move |style| style.bg(fills.ghost))
                    .child(icon("plus", 17., plain(tokens.ink_icon)))
                    .tooltip(hint(
                        t("New Tab"),
                        browser.viewport.overlay_cell(),
                        palette.dark,
                    ))
                    .on_click(cx.listener(|view, _, window, cx| view.request_new_tab(window, cx))),
            ),
        )
        .child(drag_region(DRAG_WIDTH).flex_grow())
}

/// The zone of the pinned tabs, `width` wide: it holds them with 10 px at each end for the flare
/// of one in front, and scrolls only when there are more of them than it has room for.
fn pinned_zone(tabs: Vec<AnyElement>, width: f32, moving: bool) -> Stateful<Div> {
    div()
        .id("pinned-tabs")
        .h_full()
        .w(px(width))
        .flex_none()
        .flex()
        .items_end()
        .px(px(ZONE_PADDING))
        .when(!moving, |zone| zone.overflow_x_scroll())
        .children(tabs)
}

/// Where the tab at `index` of `items` stands among its neighbours.
fn place(items: &[Item<'_>], index: usize) -> Place {
    let Some(slot) = items[index].lead() else {
        return Place::default();
    };
    let before = index.checked_sub(1).map(|before| &items[before]);
    let after = items.get(index + 1);
    Place {
        tick: before.is_some_and(|previous| previous.lead().is_some() && !previous.in_front()),
        previous: before.and_then(Item::hover_group),
        run: slot.tab.group.as_deref().map(|name| Run {
            color: slot.tab.group_color,
            last: after
                .and_then(Item::lead)
                .is_none_or(|next| next.tab.group.as_deref() != Some(name)),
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

    use super::{
        GAP, MIN_ACTIVE_WIDTH, NEW_TAB_BUTTON, NEW_TAB_MARGIN_TOP, NEW_TAB_PULL, STRIP_PADDING,
        Span, horizontal_height, lights_row, measure, tab::Fit,
    };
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
        let (_, content, widths) =
            measure(slots.iter().copied().map(Span::of), limit, STRIP_PADDING);
        (
            widths.into_iter().map(|(width, _)| width).collect(),
            content,
        )
    }

    /// The strip is as tall as the canvas draws it whatever the window's buttons are: 4 px of the
    /// frame, then a row of 46 whose middle is 27 px from the top of the window.
    #[test]
    fn the_strip_is_as_tall_as_the_canvas_draws_it() {
        assert_eq!(horizontal_height(), 50.);
        assert_eq!(lights_row(), 54.);
    }

    /// The button for a new tab has the same margin on two sides: 6 px from the last tab, and 6 px
    /// over the strip's bottom edge. Its row is 46 px under the frame's 4, and centres its margin
    /// box, which is the button and the margin above it.
    #[test]
    fn the_new_tab_button_is_as_far_from_the_tabs_as_from_the_bottom_edge() {
        let (frame, row) = (4., horizontal_height() - 4.);
        let top = frame + (row - (NEW_TAB_MARGIN_TOP + NEW_TAB_BUTTON)) / 2. + NEW_TAB_MARGIN_TOP;
        let bottom_margin = horizontal_height() - (top + NEW_TAB_BUTTON);
        let tab_margin = STRIP_PADDING + GAP - NEW_TAB_PULL;
        assert_eq!((top, bottom_margin, tab_margin), (12., 6., 6.));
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
