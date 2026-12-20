//! How a window's width is shared between the sidebar of tabs, the column of the strip of tabs and
//! the toolbar, the page, and the agent's panel.

/// The widths of a window's parts, in points.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) struct Widths {
    /// What the strip of tabs and the toolbar run across: the window less the sidebar of tabs, and
    /// less the agent's panel when that stands at the right, the window's whole height.
    pub column: f32,
    /// What the page has: the window less the sidebar of tabs and the agent's panel.
    pub page: f32,
    /// What the agent's panel at the right takes from the strip and the toolbar: nothing when it
    /// is shut or on the left, where it stands under them beside the page.
    pub beside: f32,
}

impl Widths {
    pub(super) fn of(width: f32, rail: f32, panel: f32, panel_left: bool) -> Self {
        let beside = if panel > 0. && !panel_left { panel } else { 0. };
        Self {
            column: width - rail - beside,
            page: width - panel - rail,
            beside,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::Widths;

    /// The panel at the right is as tall as the window, so the strip and the toolbar leave it its
    /// room and the page has the same width as they do; the one at the left, or none, takes
    /// nothing from them.
    #[test]
    fn the_panel_at_the_right_takes_its_room_from_the_strip_and_the_toolbar() {
        let right = Widths::of(1440., 0., 416., false);
        assert_eq!(
            right,
            Widths {
                column: 1024.,
                page: 1024.,
                beside: 416.
            }
        );
        // With the sidebar of tabs beside them, which has its own width.
        let with_rail = Widths::of(1440., 260., 416., false);
        assert_eq!(with_rail.column, 764.);
        assert_eq!(with_rail.page, 764.);
        let left = Widths::of(1440., 0., 416., true);
        assert_eq!((left.column, left.page, left.beside), (1440., 1024., 0.));
        let shut = Widths::of(1440., 0., 0., false);
        assert_eq!((shut.column, shut.page, shut.beside), (1440., 1440., 0.));
    }
}
