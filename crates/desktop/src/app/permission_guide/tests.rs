use super::place::{
    CARD_HEIGHT, CARD_WIDTH, Frame, MARGIN_TOP, MARGIN_X, card_origin, card_waiting, screen_of,
    window_origin, window_size,
};
use crate::app::system_pane::SystemPane;

/// A 1512 × 945 screen less a 33-point menu bar and no Dock, as a 14-inch MacBook Pro has it.
const SCREEN: Frame = Frame {
    x: 0.,
    y: 33.,
    width: 1512.,
    height: 912.,
};

fn settings(x: f64, y: f64, height: f64) -> Frame {
    Frame {
        x,
        y,
        width: 715.,
        height,
    }
}

#[test]
fn the_card_stands_under_the_pane_just_below_system_settings() {
    let window = settings(300., 100., 600.);
    let (x, y) = card_origin(window, SCREEN);
    // Centred under the pane: the window less its 230-point list of sections.
    assert_eq!(x, (300. + 230. + (715. - 230. - CARD_WIDTH) / 2.).round());
    assert_eq!(y, 100. + 600. + 10.);
}

#[test]
fn where_the_screen_ends_first_the_card_moves_up_over_the_window() {
    let window = settings(300., 120., 800.);
    let (_, y) = card_origin(window, SCREEN);
    assert_eq!(y, SCREEN.y + SCREEN.height - CARD_HEIGHT - 12.);
    assert!(
        y < 120. + 800.,
        "it overlaps the window's bottom rather than leaving the screen"
    );
}

#[test]
fn the_card_never_leaves_the_screen_sideways() {
    let right = card_origin(settings(1300., 100., 500.), SCREEN);
    assert_eq!(right.0, SCREEN.width - CARD_WIDTH - 12.);
    let left = card_origin(settings(-500., 100., 500.), SCREEN);
    assert_eq!(left.0, 12.);
}

#[test]
fn the_screen_is_the_one_with_most_of_the_window() {
    let second = Frame {
        x: 1512.,
        y: 0.,
        width: 1920.,
        height: 1080.,
    };
    let areas = [SCREEN, second];
    assert_eq!(screen_of(settings(1700., 100., 600.), &areas), Some(second));
    // 512 of its 715 points on the first screen, 203 on the second.
    assert_eq!(screen_of(settings(1000., 100., 600.), &areas), Some(SCREEN));
    // Off every screen (it is moving between them): the first.
    assert_eq!(screen_of(settings(9000., 100., 600.), &areas), Some(SCREEN));
    assert_eq!(screen_of(settings(0., 0., 600.), &[]), None);
}

#[test]
fn the_window_holds_the_card_and_the_room_for_its_shadow() {
    let (width, height) = window_size();
    assert!(width > CARD_WIDTH && height > CARD_HEIGHT);
    assert_eq!(
        window_origin((100., 200.)),
        (100. - MARGIN_X, 200. - MARGIN_TOP)
    );
    let (x, y) = card_waiting(SCREEN);
    assert!(x > SCREEN.x && x + CARD_WIDTH < SCREEN.x + SCREEN.width);
    assert!(y > SCREEN.y && y + CARD_HEIGHT < SCREEN.y + SCREEN.height);
}

#[test]
fn only_a_list_that_takes_a_dropped_app_gets_the_card() {
    assert_eq!(
        SystemPane::FullDiskAccess.takes_dropped_apps(),
        cfg!(target_os = "macos")
    );
    for pane in [
        SystemPane::Camera,
        SystemPane::Microphone,
        SystemPane::Captions,
        SystemPane::Trackpad,
        SystemPane::Accessibility,
    ] {
        assert!(!pane.takes_dropped_apps());
    }
}

#[cfg(target_os = "macos")]
mod card {
    use std::path::PathBuf;

    use gpui::TestAppContext;

    use super::super::{Ask, view::GuideView};
    use crate::app::system_pane::SystemPane;

    const ASK: Ask = Ask {
        pane: SystemPane::FullDiskAccess,
        why: "Sid needs it to bring Chrome’s bookmarks, history and extensions.",
        then: "Chrome’s data comes along when Sid opens again.",
    };

    #[test]
    fn the_card_says_what_is_left_only_once_system_settings_took_sid() {
        let mut app = TestAppContext::single();
        let (view, cx) = app.add_window_view(|window, cx| {
            GuideView::new(ASK, PathBuf::from("/Applications/SID.app"), window, cx)
        });
        cx.run_until_parked();
        view.update(cx, |view, cx| view.drag_ended(false, cx));
        cx.run_until_parked();
        assert!(!view.read_with(cx, |view, _| view.is_done()));
        view.update(cx, |view, cx| view.drag_ended(true, cx));
        cx.run_until_parked();
        assert!(view.read_with(cx, |view, _| view.is_done()));
        // Asking again starts over.
        view.update(cx, |view, cx| view.ask(ASK, cx));
        cx.run_until_parked();
        assert!(!view.read_with(cx, |view, _| view.is_done()));
    }
}
