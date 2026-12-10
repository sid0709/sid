use gpui::{AnyElement, Bounds, Pixels, Render, TestAppContext, VisualTestContext};

use crate::chrome;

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
            let (groups, search) = if width == COLLAPSED_WIDTH {
                (
                    collapsed::strip_tile("tile-groups", "tab-groups", "Tab groups", palette),
                    collapsed::strip_tile("tile-search", "tab-search", "Search tabs", palette),
                )
            } else {
                (
                    flyout::named("flyout-groups", "tab-groups", "Tab groups", palette),
                    flyout::named("flyout-search", "tab-search", "Tab search", palette),
                )
            };
            div()
                .w(px(width))
                .flex()
                .flex_col()
                .child(controls(
                    expand_tile(palette).debug_selector(|| "expand".into()),
                    groups.debug_selector(|| "groups".into()),
                    search.debug_selector(|| "search".into()),
                ))
                .child(divider(palette).debug_selector(|| "divider".into()))
                .into_any_element()
        });
        let room = width - 2. * RAIL_PAD;
        let expand = bounds(cx, "expand");
        assert!(near(expand.left(), RAIL_PAD) && near(expand.top(), RAIL_PAD));
        assert!(near(expand.size.width, TILE) && near(expand.size.height, TILE));
        for (name, top) in [
            ("groups", RAIL_PAD + TILE + STRIP_GAP),
            ("search", RAIL_PAD + TILE + STRIP_GAP + STRIP_ROW + PAIR_GAP),
        ] {
            let control = bounds(cx, name);
            assert!(
                near(control.left(), RAIL_PAD),
                "{name} at {width}: {control:?}"
            );
            assert!(near(control.top(), top), "{name} at {width}: {control:?}");
            assert!(near(control.size.height, STRIP_ROW), "{name} at {width}");
            // A tile is as wide as the tile; a row is as wide as the sidebar has room for.
            let expected = if width == COLLAPSED_WIDTH { TILE } else { room };
            assert!(
                near(control.size.width, expected),
                "{name} at {width}: {control:?}"
            );
        }
        let divider = bounds(cx, "divider");
        assert!(near(divider.top(), CONTROLS_HEIGHT), "{divider:?}");
        assert!(near(divider.left(), RAIL_PAD) && near(divider.size.width, room));
    }
}

#[test]
fn panels_hang_from_what_opens_them_and_those_from_the_footer_sit_above_it() {
    let line = toolbar::HEIGHT;
    let rows = Rows {
        workspace: true,
        favorite_lines: 1,
    };
    assert_eq!(
        panel_top(Popup::Workspaces, line, rows),
        Some(line + 1. + BODY_PAD + WORKSPACE_ROW + PANEL_GAP),
        "under the row that has the button, and not at the foot of the sidebar"
    );
    assert_eq!(
        panel_top(Popup::AddFavorite, line, rows),
        Some(line + 1. + BODY_PAD + WORKSPACE_ROW + BODY_GAP + FAVORITE_ROW + PANEL_GAP),
        "under the favorites: the workspace row, the gap after it, one line of tiles"
    );
    // Each line of favorites pushes it down by the tile and the gap between lines.
    let two = Rows {
        favorite_lines: 2,
        ..rows
    };
    assert_eq!(
        panel_top(Popup::AddFavorite, line, two),
        panel_top(Popup::AddFavorite, line, rows).map(|top| top + FAVORITE_ROW + FAVORITE_GAP)
    );
    // With one workspace there is no row above the favorites.
    let alone = Rows {
        workspace: false,
        ..rows
    };
    assert_eq!(
        panel_top(Popup::AddFavorite, line, alone),
        Some(line + 1. + BODY_PAD + FAVORITE_ROW + PANEL_GAP)
    );
    assert_eq!(
        panel_top(Popup::TabSearch, line, rows),
        Some(line + PANEL_GAP)
    );
    assert_eq!(
        panel_top(Popup::TabGroups, line, rows),
        Some(line + PANEL_GAP)
    );
    // What opens from the footer sits above it.
    assert_eq!(panel_top(Popup::History, line, rows), None);
    assert_eq!(panel_top(Popup::Bookmarks, line, rows), None);
    assert_eq!(panel_top(Popup::AddWorkspace, line, rows), None);
}

#[test]
fn a_tab_has_its_icon_in_one_place_in_a_tile_a_row_and_a_control() {
    // The middle of a tile, which is the middle of the collapsed sidebar...
    let middle = COLLAPSED_WIDTH / 2.;
    // ...is where a row of the expanded sidebar and of the flyout has its 16 px icon, and a
    // named control too.
    assert_eq!(RAIL_PAD + ICON_INSET + 16. / 2., middle);
    assert_eq!(CONTROLS_HEIGHT, 126.);
}
