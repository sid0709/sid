//! The measures of the top of the window that were read off the canvas (the horizontal board at
//! 1440 × 900, version 1797615950-7811 of the browser canvas), so that a change of them is seen.

use super::*;

fn px_of(pixels: gpui::Pixels) -> f32 {
    pixels.into()
}

/// The `header` is 50 px: 4 px of the frame above a row of 46, where a tab 40 px tall stands on the
/// bottom edge with 7 px corners and 7 px curves at its feet.
#[test]
fn the_strip_has_the_measures_of_the_canvas() {
    assert_eq!(px_of(strip::HEIGHT), 50.);
    assert_eq!(px_of(strip::PAD_TOP), 4.);
    assert_eq!(px_of(strip::TAB_HEIGHT), 40.);
    assert_eq!(px_of(strip::TAB_RADIUS), 7.);
    assert_eq!(px_of(strip::FLARE), 7.);
    // The wash inside a tab, the tick between two tabs, and the × (20 px, 8 in, 9 down).
    assert_eq!(px_of(strip::WASH_RADIUS), 6.);
    assert_eq!(
        (px_of(strip::TICK_TOP), px_of(strip::TICK_BOTTOM)),
        (12., 14.)
    );
    assert_eq!(
        (
            px_of(strip::CLOSE),
            px_of(strip::CLOSE_RADIUS),
            px_of(strip::CLOSE_END),
            px_of(strip::CLOSE_TOP)
        ),
        (20., 4., 8., 9.)
    );
    // A group's label: 26 px tall, 6 px corners, a folder of 14 px before the name.
    assert_eq!(px_of(strip::LABEL_HEIGHT), 26.);
    assert_eq!(px_of(strip::LABEL_RADIUS), 6.);
    assert_eq!(strip::LABEL_FOLDER, 14.);
    // The spaces: an 8 px tray with chips of 6 px corners, the button of the tab actions, and the
    // button for a new tab.
    assert_eq!(px_of(strip::SPACES_RADIUS), 8.);
    assert_eq!(px_of(strip::SPACE_RADIUS), 6.);
    assert_eq!(px_of(strip::ACTIONS_BUTTON), 30.);
    assert_eq!(px_of(strip::NEW_TAB_RADIUS), 6.);
}

/// The toolbar is 48 px under the strip's 50; the address is a field of 36 px with 10 px corners,
/// the buttons that go back and on have 8, those at the end have 10, and the star, the link and the
/// agent's chip inside the address are 28 px with 6: the address's 10 less the 4 they stand in.
#[test]
fn the_toolbar_has_the_measures_of_the_canvas() {
    assert_eq!(px_of(toolbar::HEIGHT), 48.);
    assert_eq!(px_of(toolbar::BUTTON), 32.);
    assert_eq!(px_of(toolbar::NAV_RADIUS), 8.);
    assert_eq!(px_of(toolbar::BUTTON_RADIUS), 10.);
    assert_eq!(px_of(toolbar::ADDRESS_HEIGHT), 36.);
    assert_eq!(px_of(toolbar::ADDRESS_RADIUS), 10.);
    assert_eq!(px_of(toolbar::INNER_BUTTON), 28.);
    assert_eq!(px_of(toolbar::INNER_RADIUS), 6.);
    assert_eq!(
        px_of(toolbar::ADDRESS_RADIUS)
            - (px_of(toolbar::ADDRESS_HEIGHT) - px_of(toolbar::INNER_BUTTON)) / 2.,
        px_of(toolbar::INNER_RADIUS)
    );
    assert_eq!(px_of(toolbar::CHIP_HEIGHT), 28.);
    assert_eq!(px_of(toolbar::CHIP_RADIUS), 6.);
    assert_eq!(
        (
            px_of(toolbar::CHIP_PAD_LEFT),
            px_of(toolbar::CHIP_MARK),
            px_of(toolbar::CHIP_GAP),
            px_of(toolbar::CHIP_PAD_RIGHT)
        ),
        (4., 20., 6., 10.)
    );
    assert_eq!(
        (px_of(toolbar::CHIP_TEXT), px_of(toolbar::CHIP_LINE)),
        (12., 16.)
    );
}

/// The chip in front among the spaces lies on `0 1px 1px` and `0 2px 6px`, in both themes.
#[test]
fn the_chip_in_front_lifts_as_the_canvas_has_it() {
    for dark in [false, true] {
        let chip = Tokens::of(dark).shadow_chip;
        assert_eq!(
            chip.iter().map(|l| (l.y, l.blur)).collect::<Vec<_>>(),
            [(1., 1.), (2., 6.)]
        );
    }
}

/// A fill laid over its ground as one colour: half white over black is mid grey, and a fill with
/// nothing in it leaves the ground as it is.
#[test]
fn a_fill_over_its_ground_is_one_colour() {
    let black = Rgba {
        r: 0.,
        g: 0.,
        b: 0.,
        a: 1.,
    };
    let half_white = Rgba {
        r: 1.,
        g: 1.,
        b: 1.,
        a: 0.5,
    };
    let grey = over(black, half_white);
    assert_eq!((grey.r, grey.g, grey.b, grey.a), (0.5, 0.5, 0.5, 1.));
    let nothing = Rgba {
        r: 1.,
        g: 0.,
        b: 0.,
        a: 0.,
    };
    assert_eq!(over(black, nothing), black);
}

/// A button's corners are a rectangle's: the field's 12 on the usual height, less on a small one,
/// and never a pill.
#[test]
fn a_button_is_a_rounded_rectangle_whatever_its_height() {
    assert_eq!(radius::BUTTON, radius::FIELD);
    let corners = |height: f32| px_of(radius::button(height));
    assert_eq!(corners(34.), 12.);
    assert_eq!(corners(32.), 12.);
    assert_eq!(corners(30.), 11.);
    assert_eq!(corners(28.), 10.);
    assert_eq!(corners(24.), 9.);
    assert_eq!(corners(20.), 8.);
    // However tall, never round.
    assert_eq!(corners(60.), 12.);
}
