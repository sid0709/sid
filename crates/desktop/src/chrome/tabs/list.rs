//! What the list of the sidebar of vertical tabs holds, as the canvas draws it: the space's name,
//! the line under it, the row that opens a tab, and the tabs, the groups among them as folders.

mod folder;
mod header;

use std::collections::HashSet;

use gpui::{AnyElement, Context, Div, FontWeight, div, prelude::*, px, rgb};

use crate::{lively::Palette, window::BrowserWindow};

use super::row;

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
    let mut children = vec![
        header::space(browser, palette, cx).into_any_element(),
        header::divider(browser, palette, cx).into_any_element(),
        header::new_tab(palette, cx).into_any_element(),
    ];
    // The order the tabs are shown in, which a range picked from one to another follows.
    let mut listed = Vec::new();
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
                children
                    .push(folder::group(group, &today, browser, palette, cx).into_any_element());
            }
        } else {
            listed.extend((!tab.closing).then_some(tab.tab.id));
            children.push(row(tab, browser, show_ring, false, palette, cx).into_any_element());
        }
    }
    if !earlier.is_empty() {
        children.push(section("Earlier", palette).into_any_element());
        listed.extend(
            earlier
                .iter()
                .filter(|slot| !slot.closing)
                .map(|slot| slot.tab.id),
        );
        children.extend(
            earlier
                .into_iter()
                .map(|tab| row(tab, browser, show_ring, false, palette, cx).into_any_element()),
        );
    }
    browser.tab_drag.rects.note_listed(listed);
    children
}

/// The name of a part of the list that is only the tabs that were not seen today.
fn section(label: &'static str, palette: Palette) -> Div {
    div()
        .pt(px(14.))
        .pb(px(2.))
        .pl(px(10.))
        .text_size(px(12.))
        .line_height(px(16.))
        .text_color(rgb(palette.muted))
        .font_weight(FontWeight::SEMIBOLD)
        .child(crate::locale::t(label))
}
