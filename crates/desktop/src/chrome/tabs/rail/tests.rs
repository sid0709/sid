use gpui::{AnyElement, Bounds, Pixels, Render, TestAppContext, VisualTestContext};

use crate::chrome::{self, TABS_WIDTH};

use super::*;

/// A view that draws what a test gives it: a list that scrolls and a tooltip both need a view
/// to be drawn in.
struct Harness(Box<dyn Fn() -> AnyElement>);

impl Render for Harness {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        (self.0)()
    }
}

fn drawn(
    app: &mut TestAppContext,
    build: impl Fn() -> AnyElement + 'static,
) -> &mut VisualTestContext {
    let (_, cx) = app.add_window_view(|_, _| Harness(Box::new(build)));
    cx
}

fn bounds(cx: &mut VisualTestContext, name: &'static str) -> Bounds<Pixels> {
    cx.debug_bounds(name)
        .unwrap_or_else(|| panic!("{name} was not drawn"))
}

fn near(actual: Pixels, expected: f32) -> bool {
    (f32::from(actual) - expected).abs() < 0.51
}

/// A stand-in for something of the sidebar that is `height` tall, drawn where it lands.
fn stand_in(name: &'static str, height: f32) -> Div {
    div()
        .h(px(height))
        .flex_none()
        .debug_selector(move || name.into())
}

/// Draws `rows` rows of the list with the button after them, over a footer, in a sidebar 300
/// px tall.
fn draw_list(app: &mut TestAppContext, rows: usize) -> &mut VisualTestContext {
    drawn(app, move || {
        let rows = (0..rows).map(|row| {
            let tab = div().h(px(TAB_ROW)).flex_none();
            match row {
                0 => tab.debug_selector(|| "first".into()),
                _ => tab,
            }
        });
        let list = list_then_button(
            "test-list",
            rows,
            stand_in("plus", TAB_ROW).mt(px(2.)),
            &ScrollHandle::new(),
        );
        div()
            .w(px(TABS_WIDTH))
            .h(px(300.))
            .flex()
            .flex_col()
            .child(list_over_footer(list, stand_in("footer", 38.)))
            .into_any_element()
    })
}

#[test]
fn the_new_tab_button_follows_a_short_list() {
    let mut app = TestAppContext::single();
    let cx = draw_list(&mut app, 3);
    // Three rows and the two gaps between them, then the button's own margin.
    let plus = bounds(cx, "plus");
    assert!(near(plus.top(), 3. * TAB_ROW + 2. * 2. + 2.), "{plus:?}");
    // The footer is at the foot of the sidebar, with the room between.
    let footer = bounds(cx, "footer");
    assert!(near(footer.bottom(), 300.), "{footer:?}");
    assert!(plus.bottom() < footer.top());
}

#[test]
fn the_new_tab_button_stays_in_view_beside_a_long_list() {
    let mut app = TestAppContext::single();
    // Far more rows than the 300 px have room for.
    let cx = draw_list(&mut app, 40);
    let footer = bounds(cx, "footer");
    let plus = bounds(cx, "plus");
    assert!(near(footer.bottom(), 300.), "{footer:?}");
    assert!(
        near(plus.bottom(), f32::from(footer.top())),
        "the button sits on the footer, not past it: {plus:?} over {footer:?}"
    );
    assert!(
        near(bounds(cx, "first").top(), 0.),
        "the list begins at the top"
    );
}

/// The reason the flyout and the collapsed sidebar share `controls`: each control has to be
/// where it is in the other, with the flyout's named and as wide as the sidebar.
#[test]
fn the_controls_keep_their_places_as_the_sidebar_widens() {
    let palette = chrome::palette(true);
    for width in [COLLAPSED_WIDTH, TABS_WIDTH] {
        let mut app = TestAppContext::single();
        let cx = drawn(&mut app, move || {
            let search = if width == COLLAPSED_WIDTH {
                collapsed::strip_tile("tile-search", "tab-search", "Search tabs", palette)
            } else {
                flyout::named("flyout-search", "tab-search", "Search tabs", palette)
            };
            div()
                .w(px(width))
                .flex()
                .flex_col()
                .child(controls(
                    expand_tile(palette).debug_selector(|| "expand".into()),
                    search.debug_selector(|| "search".into()),
                ))
                .child(divider(palette).debug_selector(|| "divider".into()))
                .into_any_element()
        });
        let room = width - 2. * RAIL_PAD;
        let expand = bounds(cx, "expand");
        assert!(near(expand.left(), RAIL_PAD) && near(expand.top(), RAIL_PAD));
        assert!(near(expand.size.width, TILE) && near(expand.size.height, TILE));
        let search = bounds(cx, "search");
        assert!(
            near(search.left(), RAIL_PAD),
            "search at {width}: {search:?}"
        );
        assert!(
            near(search.top(), RAIL_PAD + TILE + STRIP_GAP),
            "search at {width}: {search:?}"
        );
        assert!(near(search.size.height, STRIP_ROW), "search at {width}");
        // A tile is as wide as the tile; a row is as wide as the sidebar has room for.
        let expected = if width == COLLAPSED_WIDTH { TILE } else { room };
        assert!(
            near(search.size.width, expected),
            "search at {width}: {search:?}"
        );
        let divider = bounds(cx, "divider");
        assert!(near(divider.top(), CONTROLS_HEIGHT), "{divider:?}");
        assert!(near(divider.left(), RAIL_PAD) && near(divider.size.width, room));
    }
}

#[test]
fn panels_hang_from_what_opens_them_and_those_from_the_foot_sit_above_it() {
    let tile = f32::from(rail::FAVORITE_HEIGHT);
    let between = f32::from(rail::FAVORITE_GAP);
    let hang = Hang {
        favorites_start: 100.,
        favorite_lines: 1,
        from_foot: false,
    };
    assert_eq!(
        panel_top(Popup::AddFavorite, hang),
        Some(100. + tile + PANEL_GAP),
        "under the favorites: one line of tiles"
    );
    assert_eq!(
        panel_top(Popup::Workspaces, hang),
        Some(100. + tile + f32::from(rail::GAP) + 2. + f32::from(rail::SPACE_HEIGHT) + PANEL_GAP),
        "under the row with the space's name, which is after the favorites, the room between the \
         parts and the list's own padding"
    );
    // Each line of favorites pushes them down by the tile and the gap between lines.
    let two = Hang {
        favorite_lines: 2,
        ..hang
    };
    for popup in [Popup::AddFavorite, Popup::Workspaces] {
        assert_eq!(
            panel_top(popup, two),
            panel_top(popup, hang).map(|top| top + tile + between)
        );
    }
    // The search of tabs hangs from its own button, in the window, and not from the sidebar.
    assert_eq!(panel_top(Popup::TabSearch, hang), None);
    // What opens from the foot sits above it.
    assert_eq!(panel_top(Popup::History, hang), None);
    assert_eq!(panel_top(Popup::Bookmarks, hang), None);
    assert_eq!(panel_top(Popup::AddWorkspace, hang), None);
}

#[test]
fn the_spaces_hang_from_the_foot_when_the_foot_opened_them() {
    let top = Hang {
        favorites_start: 100.,
        favorite_lines: 1,
        from_foot: false,
    };
    let foot = Hang {
        from_foot: true,
        ..top
    };
    // Opened from the row with the space's name, they hang under it, and so does the choice of an
    // icon; opened from the foot, they sit above it with the rest of what the foot opens.
    for popup in [Popup::Workspaces, Popup::WorkspaceIcon(1)] {
        assert!(panel_top(popup, top).is_some(), "{popup:?} from the top");
        assert_eq!(panel_top(popup, foot), None, "{popup:?} from the foot");
    }
    // What hangs from the favorites does so wherever the press was.
    assert_eq!(
        panel_top(Popup::AddFavorite, foot),
        panel_top(Popup::AddFavorite, top)
    );
}

#[test]
fn a_press_in_the_lower_half_of_the_window_is_the_foots() {
    use gpui::{point, px};
    // A window 800 tall: the row with the space's name is near its top, the foot near its bottom.
    assert!(!opened_from_foot(Some(point(px(80.), px(130.))), 800.));
    assert!(opened_from_foot(Some(point(px(80.), px(760.))), 800.));
    // Right at the middle is still the top's, and a panel opened with no pointer hangs from it.
    assert!(!opened_from_foot(Some(point(px(80.), px(400.))), 800.));
    assert!(!opened_from_foot(None, 800.));
}

#[test]
fn a_tab_has_its_icon_in_one_place_in_a_tile_a_row_and_a_control() {
    // The middle of a tile, which is the middle of the collapsed sidebar...
    let middle = COLLAPSED_WIDTH / 2.;
    // ...is where a row of the flyout has its 16 px icon, and a named control too.
    assert_eq!(RAIL_PAD + ICON_INSET + 16. / 2., middle);
    assert_eq!(CONTROLS_HEIGHT, 92.);
}

#[test]
fn the_expanded_sidebar_is_the_canvases_width_with_room_for_four_favorites() {
    assert_eq!(TABS_WIDTH, f32::from(rail::WIDTH));
    let room = TABS_WIDTH - f32::from(rail::PAD_LEFT) - f32::from(rail::PAD_RIGHT);
    assert_eq!(room, 242.);
    // A favorite is wide enough for its 22 px icon with a good margin.
    let tile = (room - 3. * f32::from(rail::FAVORITE_GAP)) / 4.;
    assert!(tile > 40.);
    // A row has room for its icon, a gap, a title and the room the × keeps.
    assert!(room - f32::from(rail::ROW_INSET) - f32::from(rail::CLOSE_ROOM) - 16. - 10. > 120.);
}

/// The first row of the sidebar stands where the canvas puts it (the vertical board at 1440 × 900):
/// 36 px under 8 of padding, which ends 44 px down, and the favorites begin 10 px further down, at
/// 54. The address and the navigation are no longer in the sidebar to push them down.
#[test]
fn the_first_row_of_the_sidebar_stands_where_the_canvas_puts_it() {
    assert_eq!(top::title_height(), 44.);
    assert_eq!(top::body_start(), 54.);
    assert_eq!(
        top::body_start(),
        top::title_height() + f32::from(rail::GAP)
    );
}
