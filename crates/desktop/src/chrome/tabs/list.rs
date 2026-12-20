//! What the list of the sidebar of vertical tabs holds, as the canvas draws it: the space's name,
//! the line under it, the row that opens a tab, and the tabs, the groups among them as folders.

mod folder;
mod header;
mod pair;

use std::collections::HashSet;

use gpui::{AnyElement, Context, Div, FontWeight, div, prelude::*, px, rgb};

use crate::{chrome::flip::Key, lively::Palette, window::BrowserWindow};

use super::{VisualTab, row, transitions::partner_at};

pub(super) fn sections(
    browser: &BrowserWindow,
    palette: Palette,
    cx: &Context<BrowserWindow>,
) -> Vec<AnyElement> {
    let show_ring = browser.profile.preferences.performance.show_inactive_ring;
    let day = browser.clock.date().to_julian_day();
    let unpinned: Vec<&VisualTab> = browser
        .tab_transitions
        .iter()
        .filter(|slot| !slot.tab.pinned)
        .collect();
    let stale = |slot: &VisualTab| {
        slot.tab.group.is_none()
            && !slot.selected
            && slot.tab.last_viewed_day.is_some_and(|last| last < day)
    };
    // The two tabs of a split view are as old as the newer of them, so that they stay in one place.
    let (earlier, today): (Vec<&VisualTab>, Vec<&VisualTab>) =
        unpinned.iter().copied().partition(|slot| {
            stale(slot)
                && browser.tabs.split_partner(slot.tab.id).is_none_or(|other| {
                    unpinned
                        .iter()
                        .find(|candidate| candidate.tab.id == other)
                        .is_none_or(|partner| stale(partner))
                })
        });
    let mut children = vec![
        header::space(browser, palette, cx).into_any_element(),
        header::divider(browser, palette, cx).into_any_element(),
        browser.flip.part(Key::NewTab, header::new_tab(palette, cx)),
    ];
    // The order the tabs are shown in, which a range picked from one to another follows.
    let mut listed = Vec::new();
    let mut groups = HashSet::new();
    let mut index = 0;
    while index < today.len() {
        let tab = today[index];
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
            index += 1;
        } else if let Some(at) = partner_at(&today, index, &browser.tabs) {
            // The two tabs of a split view stand on one tray.
            listed.extend([tab.tab.id, today[at].tab.id]);
            children.extend(pair::rows(
                &today[index..=at],
                false,
                browser,
                show_ring,
                palette,
                cx,
            ));
            index = at + 1;
        } else {
            listed.extend((!tab.closing).then_some(tab.tab.id));
            children.push(browser.flip.part(
                Key::Tab(tab.tab.id),
                row(tab, browser, show_ring, false, palette, cx),
            ));
            index += 1;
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
        children.extend(pair::rows(&earlier, false, browser, show_ring, palette, cx));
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
