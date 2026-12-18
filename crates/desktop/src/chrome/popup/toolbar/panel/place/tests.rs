use design_tokens::Tokens;

use super::{ABOVE, BELOW, EDGE, LEAST_ROOM, MARGIN, Request, SIDE, Screen, Spot};
use crate::chrome::popup::{Popup, look::edge};

/// A 1440 × 900 screen with the menu bar over it (25) and the Dock under it (70): 805 free points,
/// from 70 up to 875 in AppKit's points.
const SCREEN: Screen = Screen {
    left: 0.,
    right: 1440.,
    bottom: 70.,
    top: 875.,
};

/// A menu of the browser's 288 across, under a button whose bottom is at `top`, with its right edge
/// at the screen's right end less the 12 the window keeps.
fn menu(top: f64) -> Request {
    Request::new(Popup::More, 288., 1140., top, SCREEN)
}

/// Where the card stands on the screen for a panel at `spot`: its top left corner is where the
/// panel's view draws it, [`SIDE`] in and [`ABOVE`] down.
fn card(spot: Spot, height: f64) -> (f64, f64, f64) {
    let top = spot.top - f64::from(ABOVE);
    (spot.left + f64::from(SIDE), top - height, top)
}

#[test]
fn a_menu_the_screen_has_room_for_under_its_button_stands_there() {
    let spot = menu(800.).spot(300.);
    assert_eq!(
        spot,
        Spot {
            left: 1140. - f64::from(SIDE),
            top: 800. + f64::from(ABOVE),
            width: 288. + 2. * f64::from(SIDE),
            height: f64::from(ABOVE + 300. + BELOW),
        }
    );
}

/// A menu that would end under the Dock was cut off to what the screen left under its button, and
/// scrolled; Chrome's moves up, over the toolbar and over its button, to show all of it.
#[test]
fn a_menu_that_would_end_under_the_dock_stands_as_high_as_it_must() {
    let request = menu(400.);
    let spot = request.spot(600.);
    let (_, bottom, top) = card(spot, 600.);
    assert!(top > 400., "the card moved up");
    assert_eq!(bottom, SCREEN.bottom + f64::from(MARGIN));
    // Its shadow only reaches down to the screen's free part.
    assert_eq!(spot.top - spot.height, SCREEN.bottom);
    // A card that fits again under a button higher up goes back under it.
    assert_eq!(card(menu(800.).spot(600.), 600.).2, 800.);
}

#[test]
fn a_menu_taller_than_the_screen_fills_it_and_scrolls() {
    let request = menu(500.);
    assert_eq!(request.room(), 805. - 32.);
    let spot = request.spot(2000.);
    let (_, bottom, top) = card(spot, f64::from(request.room()));
    assert_eq!(top, SCREEN.top - f64::from(MARGIN));
    assert_eq!(bottom, SCREEN.bottom + f64::from(MARGIN));
    assert_eq!(spot.top - spot.height, SCREEN.bottom);
    // A screen that leaves almost nothing still gives a menu the least room, which scrolls.
    let cramped = Request::new(
        Popup::More,
        288.,
        1140.,
        90.,
        Screen {
            top: 100.,
            bottom: 0.,
            ..SCREEN
        },
    );
    assert_eq!(cramped.room(), LEAST_ROOM);
}

#[test]
fn a_menu_beside_the_screens_edge_stands_in_from_it() {
    let at = |left: f64| Request::new(Popup::More, 288., left, 800., SCREEN).spot(300.);
    // A window that reaches out of the screen's right end: the card ends [`EDGE`] before it.
    let (left, _, _) = card(at(1400.), 300.);
    assert_eq!(left + 288., SCREEN.right - f64::from(EDGE));
    // And one that reaches out of its left end.
    let (left, _, _) = card(at(-50.), 300.);
    assert_eq!(left, SCREEN.left + f64::from(EDGE));
    // Where it fits it stays under its button.
    assert_eq!(card(at(1000.), 300.).0, 1000.);
}

/// The system moves a window that reaches under the Dock or above the menu bar, and with it the
/// card, which then covers what it was meant to hang from. Whatever the menu's height and the
/// button's place, the panel stays in the screen's free part, and the card in it with its margins.
#[test]
fn the_panel_and_its_card_stay_in_the_screens_free_part() {
    let screens = [
        SCREEN,
        // The Dock at the left, the menu bar hidden.
        Screen {
            left: 80.,
            right: 1440.,
            bottom: 0.,
            top: 900.,
        },
        // A second display, left of the first, and a low one.
        Screen {
            left: -1920.,
            right: 0.,
            bottom: -180.,
            top: 620.,
        },
    ];
    for screen in screens {
        let mut top = screen.bottom - 100.;
        while top < screen.top + 100. {
            let mut height: f64 = 20.;
            while height < 2500. {
                let request = Request::new(Popup::More, 288., screen.right - 160., top, screen);
                let spot = request.spot(height as f32);
                let shown = height.min(f64::from(request.room()));
                let (left, bottom, card_top) = card(spot, shown);
                let at = format!("screen {screen:?}, button {top}, menu {height}");
                assert!(
                    spot.top <= screen.top,
                    "{at}: the panel is above the screen"
                );
                assert!(
                    spot.top - spot.height >= screen.bottom,
                    "{at}: the panel is under the screen"
                );
                assert!(
                    card_top <= screen.top - f64::from(MARGIN),
                    "{at}: the card is under the menu bar"
                );
                assert!(
                    bottom >= screen.bottom + f64::from(MARGIN),
                    "{at}: the card is under the Dock"
                );
                assert!(
                    left >= screen.left && left + 288. <= screen.right,
                    "{at}: the card is out at the side"
                );
                height += 61.;
            }
            top += 23.;
        }
    }
}

/// What is left of a shadow `beyond` points past its edge, which is blurred with a Gaussian of
/// `sigma`: the part of the Gaussian that lies farther out (Abramowitz and Stegun 7.1.26).
fn left_of(beyond: f64, sigma: f64) -> f64 {
    let x = beyond / sigma / std::f64::consts::SQRT_2;
    let t = 1. / (1. + 0.327_591_1 * x);
    let poly = t
        * (0.254_829_592
            + t * (-0.284_496_736
                + t * (1.421_413_741 + t * (-1.453_152_027 + t * 1.061_405_429))));
    0.5 * poly * (-x * x).exp()
}

/// A shadow that the panel's edge cuts off shows as a line, a grey rectangle round the card. The
/// panel's rooms at its sides and under the card hold every shadow of the toolbar's menus down to
/// less than a level of the ground (255 on a light page, a dark page's 40 at the most).
#[test]
fn the_panels_rooms_hold_the_shadows_of_its_menus() {
    let menus = [
        Popup::More,
        Popup::Profile,
        Popup::Shields,
        Popup::Proxy,
        Popup::Extensions,
        Popup::Downloads,
        Popup::ReadingList,
        Popup::Media,
    ];
    for popup in menus {
        assert!(popup.toolbar_menu());
        for dark in [false, true] {
            let ground = if dark { 40. } else { 255. };
            for shadow in edge(popup, Tokens::of(dark)) {
                let sigma = f64::from(f32::from(shadow.blur_radius));
                if sigma == 0. {
                    // A ring: a hairline that takes no room.
                    continue;
                }
                let (spread, down) = (
                    f64::from(f32::from(shadow.spread_radius)),
                    f64::from(f32::from(shadow.offset.y)),
                );
                let alpha = f64::from(shadow.color.a);
                let side = alpha * left_of(f64::from(SIDE) - spread, sigma) * ground;
                let below = alpha * left_of(f64::from(BELOW) - down - spread, sigma) * ground;
                assert!(
                    side < 1.,
                    "{popup:?}, dark {dark}: {side:.2} levels at the panel's side"
                );
                assert!(
                    below < 1.,
                    "{popup:?}, dark {dark}: {below:.2} levels under the panel"
                );
            }
        }
    }
}
