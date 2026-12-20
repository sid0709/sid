//! The two tabs of a split view in the sidebar's list, as Chrome's vertical tabs draw them: on one
//! row, side by side, each a card of half the row's width. Each keeps its icon, its title and its
//! own ×, and with the split view in front both are the card of the tab in front.

use design_tokens::rail;
use gpui::{AnyElement, Context, Div, div, prelude::*};

use crate::{chrome::flip::Key, lively::Palette, window::BrowserWindow};

use super::super::{VisualTab, row, transitions::partner_at};

/// The two halves on their row, each taking half of it. `kid` is whether the rows are those of a
/// group's tabs, which stand further in: the row does, and not the icon inside the half, which
/// has no room to spare.
pub(super) fn tray(halves: [Div; 2], kid: bool) -> Div {
    div()
        .flex_none()
        .flex()
        .items_start()
        .gap(rail::ROW_GAP)
        .when(kid, |tray| tray.ml(rail::KID_INDENT))
        .children(halves.map(|half| half.flex_1().min_w_0()))
}

/// The rows of `slots`, the two tabs of a split view on one row. `kid` is whether the rows are
/// those of a group's tabs.
pub(super) fn rows(
    slots: &[&VisualTab],
    kid: bool,
    browser: &BrowserWindow,
    show_ring: bool,
    palette: Palette,
    cx: &Context<BrowserWindow>,
) -> Vec<AnyElement> {
    let mut rows_out = Vec::with_capacity(slots.len());
    let mut index = 0;
    while index < slots.len() {
        let slot = slots[index];
        match partner_at(slots, index, &browser.tabs) {
            Some(at) => {
                // The split view is in front, or it is not: the two halves are alike in that.
                let front = slot.selected || slots[at].selected;
                rows_out.push(browser.flip.part_from(
                    Key::Tab(slot.tab.id),
                    slot.tab.group.as_deref().map(Key::group),
                    tray(
                        [slot, slots[at]].map(|half| {
                            row(&half.drawn(front), browser, show_ring, false, palette, cx)
                        }),
                        kid,
                    ),
                ));
                // A tab on its way out between the halves goes on as it was, after them.
                rows_out.extend(slots[index + 1..at].iter().map(|gone| {
                    browser.flip.part_from(
                        Key::Tab(gone.tab.id),
                        gone.tab.group.as_deref().map(Key::group),
                        row(gone, browser, show_ring, kid, palette, cx),
                    )
                }));
                index = at + 1;
            }
            None => {
                rows_out.push(browser.flip.part_from(
                    Key::Tab(slot.tab.id),
                    slot.tab.group.as_deref().map(Key::group),
                    row(slot, browser, show_ring, kid, palette, cx),
                ));
                index += 1;
            }
        }
    }
    rows_out
}
