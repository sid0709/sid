//! How much room the parts of the strip across the top take: the window's buttons, the tab
//! actions, the spaces, the zone of the pinned tabs, and the area where the other tabs scroll.

use design_tokens::strip;

use super::{VisualTab, groups};

/// Between the parts of the strip's row.
pub(super) const GAP: f32 = 6.;
/// Between two tabs.
pub(super) const TAB_GAP: f32 = 2.;
/// What the tabs' scroll area keeps free at each end: room for the flares of the first tab and of
/// the last.
pub(super) const STRIP_PADDING: f32 = 12.;
/// What the zone of the pinned tabs keeps free at each end, for the same.
pub(super) const ZONE_PADDING: f32 = 10.;
pub(super) const PIN_WIDTH: f32 = 44.;
pub(super) const MIN_TAB_WIDTH: f32 = 36.;
/// The narrowest the active tab gets, however many tabs share the strip. It is wide enough for
/// the title beside the ×, so the tab you are on can always be told by its name.
pub(super) const MIN_ACTIVE_WIDTH: f32 = 120.;
pub(super) const MAX_TAB_WIDTH: f32 = 216.;
pub(super) const NEW_TAB_BUTTON: f32 = 32.;
/// The button for a new tab stands this much nearer the tabs than the row's gap leaves it, 6 px
/// from the last tab as it is 6 px over the strip's bottom edge (the canvas leaves it 18 from the
/// one and 5 from the other, which read as uneven margins). It overlaps the end of the scroll
/// area's padding, which holds nothing but the last tab's flare.
pub(super) const NEW_TAB_PULL: f32 = 12.;
/// Its margin above, which with the centring of the row puts it from 12 to 44 in the strip: 6 over
/// the bottom edge, and level with the middle of the titles.
pub(super) const NEW_TAB_MARGIN_TOP: f32 = 2.;
/// The strip's end, which moves the window, is never narrower than this: the canvas keeps 8 px
/// after the button for a new tab.
pub(super) const DRAG_WIDTH: f32 = 8.;
pub(super) const TRAILING_INSET: f32 = 8.;
/// Before the first part where the window has no buttons of its own.
pub(super) const LEADING_INSET: f32 = 10.;

/// What a divider between two zones takes with the gaps round it.
const APART: f32 = GAP + groups::DIVIDER_ROOM + GAP;

/// Where the strip's parts stand: how wide the zone of the pinned tabs is drawn, how far in the
/// tabs' scroll area starts, and the most it can take. Before it there are the window's buttons,
/// the tab actions, the spaces, a divider and the pinned tabs with a divider of their own; after it
/// the button for a new tab and the strip's end.
pub(super) struct Row {
    pub pinned: f32,
    pub scrolls_from: f32,
    pub limit: f32,
}

/// `pinned` is how wide the pinned tabs' zone wants to be, none when there are none. It is never
/// given more than half of what the strip has for tabs, and scrolls when it is cut.
pub(super) fn row(width: f32, leading: f32, spaces_width: f32, pinned: f32) -> Row {
    let actions: f32 = strip::ACTIONS_BUTTON.into();
    let before = leading + GAP + actions + GAP + spaces_width + APART;
    let after = GAP - NEW_TAB_PULL + NEW_TAB_BUTTON + GAP + DRAG_WIDTH + TRAILING_INSET;
    let room = (width - before - after).max(0.);
    let pinned = if pinned > 0. {
        pinned.min((room - APART).max(0.) / 2.)
    } else {
        0.
    };
    let scrolls_from = before + if pinned > 0. { pinned + APART } else { 0. };
    Row {
        pinned,
        scrolls_from,
        limit: (width - scrolls_from - after).max(0.),
    }
}

/// What `measure` asks of a tab of the strip: whether it is pinned, whether it is in front, and how
/// much of it has come in (a tab opening or closing is a part of its width).
#[derive(Clone, Copy)]
pub(super) struct Span {
    pub pinned: bool,
    pub selected: bool,
    pub extent: f32,
}

impl Span {
    pub(super) fn of(slot: &VisualTab) -> Self {
        Self {
            pinned: slot.tab.pinned,
            selected: slot.selected,
            extent: slot.extent,
        }
    }

    /// The two tabs of a split view are one tab of the strip, as wide as any other: it is in front
    /// when either half is, and it is in as far as the half that is in more.
    pub(super) fn of_pair(left: &VisualTab, right: &VisualTab) -> Self {
        Self {
            pinned: false,
            selected: left.selected || right.selected,
            extent: left.extent.max(right.extent),
        }
    }
}

/// The widths of the tabs of one zone (each with the gap after it), and the width the zone takes
/// with `padding` at each end: at most `limit`.
pub(super) fn measure(
    slots: impl Iterator<Item = Span> + Clone,
    limit: f32,
    padding: f32,
) -> (f32, f32, Vec<(f32, f32)>) {
    let (pinned, pages, selected) =
        slots
            .clone()
            .fold((0., 0., 0.), |(pinned, pages, selected), slot| {
                if slot.pinned {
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
    let available = limit - 2. * padding - all_gaps - pinned * PIN_WIDTH;
    let page_width = if available < pages * MIN_ACTIVE_WIDTH {
        ((available - selected * MIN_ACTIVE_WIDTH) / (pages - selected).max(1.)).max(MIN_TAB_WIDTH)
    } else {
        (available / pages.max(1.)).clamp(MIN_TAB_WIDTH, MAX_TAB_WIDTH)
    };

    let mut gaps_left = all_gaps;
    let widths: Vec<_> = slots
        .map(|slot| {
            let base = if slot.pinned {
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
    let content = 2. * padding + widths.iter().map(|(width, gap)| width + gap).sum::<f32>();
    (content.min(limit), content, widths)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The strip's parts stand where the canvas puts them at 1,440 px: the divider after the
    /// spaces at 321, the tabs' scroll area at 812 with the pinned zone before it, the button
    /// for a new tab at 1,386.
    #[test]
    fn the_zones_stand_where_the_canvas_puts_them() {
        // Hana's strip: the window's buttons to 78, the tab actions, 191 px of spaces.
        let spaces = 191.;
        let near = |actual: f32, expected: f32| (actual - expected).abs() < 1e-3;
        let none = row(1440., 78., spaces, 0.);
        assert_eq!(none.pinned, 0.);
        // 78 + 6 + 30 + 6 + 191 + 6 + 9 + 6: the first zone starts at 332.
        assert!(near(none.scrolls_from, 332.));
        // A zone of 244.6 px (a pinned tab and a group, as drawn at 547) with its divider.
        let some = row(1440., 78., spaces, 244.6);
        assert!(near(some.pinned, 244.6));
        assert!(near(some.scrolls_from, 332. + 244.6 + 21.));
        // The scroll area takes what is left before the button for a new tab, the strip's end
        // and the gaps: its limit ends 6 - 12 + 32 + 6 + 8 + 8 px before the window's edge (the
        // button is drawn 12 nearer the tabs than the canvas has it), so that at 1,440 it ends at
        // 1,392.
        assert!(near(some.limit, 1440. - some.scrolls_from - 48.));
    }

    /// A zone of pinned tabs that wants more than half of the room is cut, so that the other
    /// tabs, the button for a new tab and the strip's end are never pushed out of the window.
    #[test]
    fn the_pinned_zone_never_takes_more_than_half_the_room() {
        let wide = row(1000., 78., 191., 5000.);
        let room = 1000. - (78. + 6. + 30. + 6. + 191. + 21.) - 48.;
        assert_eq!(wide.pinned, (room - 21.) / 2.);
        assert!(wide.limit > 0.);
        assert!(wide.scrolls_from + wide.limit + 48. <= 1000.001);
        // Nowhere to put anything: nothing takes room that is not there.
        let none = row(100., 78., 191., 100.);
        assert_eq!(none.pinned, 0.);
        assert_eq!(none.limit, 0.);
    }
}
