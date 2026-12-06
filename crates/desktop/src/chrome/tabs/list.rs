use std::collections::HashSet;

use browser_core::GroupColor;
use gpui::{AnyElement, Context, Div, FontWeight, SharedString, div, prelude::*, px, rgb};

use crate::{chrome, icons::icon, lively::Palette, window::BrowserWindow};

use super::{VisualTab, group_tone, row};

pub(super) fn sections(
    browser: &BrowserWindow,
    palette: Palette,
    cx: &Context<BrowserWindow>,
) -> Vec<AnyElement> {
    let show_ring = browser.profile.preferences.performance.show_inactive_ring;
    let day = browser.clock.date().to_julian_day();
    let (earlier, today): (Vec<_>, Vec<_>) = browser
        .tab_transitions
        .iter()
        .filter(|slot| !slot.tab.pinned)
        .partition(|slot| {
            slot.tab.group.is_none()
                && !slot.selected
                && slot.tab.last_viewed_day.is_some_and(|last| last < day)
        });
    let mut children = Vec::new();
    // The order the tabs are shown in, which a range picked from one to another follows.
    let mut listed = Vec::new();
    if !today.is_empty() {
        children.push(section("Today", 10., palette).into_any_element());
    }
    let mut groups = HashSet::new();
    for tab in &today {
        if let Some(group) = tab.tab.group.as_deref() {
            if groups.insert(group) {
                listed.extend(
                    today
                        .iter()
                        .filter(|slot| slot.tab.group.as_deref() == Some(group) && !slot.closing)
                        .map(|slot| slot.tab.id),
                );
                children.push(group_rows(group, &today, browser, palette, cx).into_any_element());
            }
        } else {
            listed.extend((!tab.closing).then_some(tab.tab.id));
            children.push(row(tab, browser, show_ring, palette, cx).into_any_element());
        }
    }
    if !earlier.is_empty() {
        children.push(section("Earlier", 16., palette).into_any_element());
        listed.extend(
            earlier
                .iter()
                .filter(|slot| !slot.closing)
                .map(|slot| slot.tab.id),
        );
        children.extend(
            earlier
                .into_iter()
                .map(|tab| row(tab, browser, show_ring, palette, cx).into_any_element()),
        );
    }
    browser.tab_drag.rects.note_listed(listed);
    children
}

fn section(label: &'static str, padding: f32, palette: Palette) -> Div {
    div()
        .pt(px(padding))
        .pb(px(4.))
        .pl(px(10.))
        .text_size(px(11.5))
        .text_color(rgb(palette.muted))
        .font_weight(FontWeight::SEMIBOLD)
        .child(label)
}

fn group_rows(
    name: &str,
    tabs: &[&VisualTab],
    browser: &BrowserWindow,
    palette: Palette,
    cx: &Context<BrowserWindow>,
) -> Div {
    let members = || {
        tabs.iter()
            .copied()
            .filter(|tab| tab.tab.group.as_deref() == Some(name))
    };
    let count = SharedString::from(members().filter(|slot| !slot.closing).count().to_string());
    let label = SharedString::from(name.to_owned());
    let collapsed = browser.tabs.group_collapsed(name);
    let color = members()
        .next()
        .map_or(GroupColor::default(), |slot| slot.tab.group_color);
    div()
        .flex()
        .flex_col()
        .gap(px(2.))
        .child(
            div()
                .id(label.clone())
                .h(px(34.))
                .flex()
                .items_center()
                .px(px(10.))
                .gap(px(10.))
                .rounded(px(10.))
                .cursor_pointer()
                .hover(move |s| s.bg(rgb(palette.wash)))
                .child(icon(
                    if collapsed { "next" } else { "down" },
                    10.,
                    palette.muted,
                ))
                .child(div().size(px(8.)).rounded_full().bg(rgb(group_tone(color))))
                .child(
                    div()
                        .flex_1()
                        .min_w_0()
                        .truncate()
                        .font_weight(FontWeight::SEMIBOLD)
                        .child(label),
                )
                .child(
                    div()
                        .text_size(px(11.))
                        .text_color(rgb(palette.muted))
                        .child(count),
                )
                .on_click(cx.listener({
                    let name = name.to_owned();
                    move |view, _, _, cx| {
                        view.tabs.toggle_group(&name);
                        cx.notify();
                    }
                })),
        )
        .when(!collapsed, |group| {
            group.child(
                div()
                    .ml(px(23.))
                    .pl(px(6.))
                    .border_l_1()
                    .border_color(rgb(palette.outline))
                    .flex()
                    .flex_col()
                    .gap(px(2.))
                    .children(members().map(|tab| {
                        row(
                            tab,
                            browser,
                            browser.profile.preferences.performance.show_inactive_ring,
                            palette,
                            cx,
                        )
                    })),
            )
        })
        .when(
            collapsed && members().any(|tab| tab.selected && !tab.closing),
            |group| {
                group
                    .border_color(rgb(chrome::accent(palette)))
                    .border_l_1()
            },
        )
}
