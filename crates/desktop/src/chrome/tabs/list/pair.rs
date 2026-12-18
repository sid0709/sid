//! The two tabs of a split view in the sidebar's list: two rows on one tray, which tells them from
//! two tabs that happen to stand together. Each row keeps its icon, its title and its own ×.

use design_tokens::{Fills, rail};
use gpui::{AnyElement, Context, Div, div, prelude::*, px};

use crate::{lively::Palette, window::BrowserWindow};

use super::super::{VisualTab, row, transitions::partner_at};

/// How far the tray goes round the rows.
const PADDING: f32 = 2.;

/// The two rows on their tray.
pub(super) fn tray(rows: [Div; 2], palette: Palette) -> Div {
    div()
        .flex_none()
        .flex()
        .flex_col()
        .gap(rail::ROW_GAP)
        .p(px(PADDING))
        .rounded(rail::ROW_RADIUS + px(PADDING))
        .bg(Fills::of(palette.dark).group)
        .children(rows)
}

/// The rows of `slots`, the two tabs of a split view on one tray. `kid` is whether the rows are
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
                rows_out.push(
                    tray(
                        [slot, slots[at]]
                            .map(|half| row(half, browser, show_ring, kid, palette, cx)),
                        palette,
                    )
                    .into_any_element(),
                );
                // A tab on its way out between the halves goes on as it was, after them.
                rows_out.extend(slots[index + 1..at].iter().map(|gone| {
                    row(gone, browser, show_ring, kid, palette, cx).into_any_element()
                }));
                index = at + 1;
            }
            None => {
                rows_out.push(row(slot, browser, show_ring, kid, palette, cx).into_any_element());
                index += 1;
            }
        }
    }
    rows_out
}
