//! The sidebar of vertical tabs, in the three shapes it takes.
//!
//! *Expanded* is the sidebar beside the toolbar, from the top of the window: the window's
//! buttons and the button that collapses it share its first row, with Tab groups and Tab search
//! at the row's end. *Collapsed* is a narrow column of icons under a toolbar that runs the width
//! of the window. Resting the pointer on it opens the *flyout*: the expanded sidebar's body over
//! the page, which does not move. All three are the same sidebar, so what they have in common is
//! drawn once, and the sizes that keep every icon where it is as the sidebar widens are shared.

mod collapsed;
mod flyout;

use gpui::{
    Context, Div, FontWeight, ObjectFit, SharedString, Stateful, Window, div, prelude::*, px, rgb,
};

use crate::{
    chrome::{
        COLLAPSED_WIDTH, RAIL_PAD, TABS_WIDTH, drag_region,
        popup::{self, Popup},
        window_inset, workspace_style,
    },
    icons::{embedded, icon},
    lively::Palette,
    sidebar::composer::tip,
    toolbar::{self, chrome_button, round_button},
    window::BrowserWindow,
};

use super::{DraggedTab, ICON_INSET, favorite, list, workspace_badge};

pub(crate) use collapsed::collapsed;
pub(crate) use flyout::flyout;

/// A tile of the collapsed sidebar: the width left between its two paddings.
const TILE: f32 = COLLAPSED_WIDTH - 2. * RAIL_PAD;
/// The room between the button that widens or narrows the sidebar and the pair under it, which
/// the collapsed sidebar and the flyout share.
const STRIP_GAP: f32 = 4.;
/// How far apart the two halves of the pair (Tab groups and Tab search) are: a hairline, so that
/// they read as one control cut in two, as they do in Chrome.
const PAIR_GAP: f32 = 2.;
/// How round the outer corners of the pair are, and the inner ones where its halves meet.
const PAIR_OUTER: f32 = 10.;
const PAIR_INNER: f32 = 4.;
/// How tall Tab groups and Tab search are, as a tile and as a row of the flyout.
const STRIP_ROW: f32 = 34.;
/// How tall a tab is, as a row and as a tile.
const TAB_ROW: f32 = 34.;
/// Where the panels that hang from the controls at the top of the expanded sidebar start.
const HEADER_PANEL_TOP: f32 = toolbar::HEIGHT + 4.;
/// How tall the controls at the top of the collapsed sidebar and of the flyout are, with the room
/// around them: the line under them is this far from the top.
const CONTROLS_HEIGHT: f32 = RAIL_PAD + TILE + STRIP_GAP + 2. * STRIP_ROW + PAIR_GAP + RAIL_PAD;

/// The expanded sidebar, `width` wide while it slides in or out.
pub(crate) fn vertical(
    browser: &BrowserWindow,
    width: f32,
    palette: Palette,
    window: &Window,
    cx: &Context<BrowserWindow>,
) -> Div {
    div()
        .w(px(width))
        .h_full()
        .relative()
        .flex_none()
        .overflow_hidden()
        .on_mouse_down(
            gpui::MouseButton::Right,
            cx.listener(|view, event: &gpui::MouseDownEvent, window, cx| {
                view.show_context(Popup::TabBar, event.position, window, cx);
            }),
        )
        .child(
            div()
                .w(px(TABS_WIDTH))
                .h_full()
                .relative()
                .flex()
                .flex_col()
                .child(header(browser, window, palette, cx))
                .child(divider(palette))
                .child(body(browser, palette, cx))
                .children(popup_in_rail(browser, HEADER_PANEL_TOP, palette, cx)),
        )
}

/// The first row of the expanded sidebar. The window's buttons are in it, then the button that
/// collapses the sidebar; Tab groups and Tab search are at its end.
fn header(
    browser: &BrowserWindow,
    window: &Window,
    palette: Palette,
    cx: &Context<BrowserWindow>,
) -> Div {
    div()
        .h(px(toolbar::HEIGHT))
        .flex_none()
        .flex()
        .items_center()
        .gap(px(4.))
        .child(drag_region(window_inset(window)))
        .child(
            chrome_button("tab-collapse", 34., palette, true)
                .tooltip(tip("Collapse Tabs", palette))
                .on_click(cx.listener(|view, _, _, cx| view.toggle_rail_collapsed(cx))),
        )
        .when(browser.kind.is_private(), |row| {
            row.child(crate::chrome::private_badge(browser.kind, palette))
        })
        .child(
            div()
                .h_full()
                .flex_1()
                .window_control_area(gpui::WindowControlArea::Drag),
        )
        .child(
            div()
                .flex_none()
                .flex()
                .items_center()
                .gap(px(PAIR_GAP))
                .mr(px(RAIL_PAD))
                .child(
                    half(
                        strip_button("strip-groups", "tab-groups", "Tab groups", palette),
                        Along::Row,
                        false,
                    )
                    .on_click(cx.listener(|view, _, window, cx| {
                        view.toggle_popup(Popup::TabGroups, window, cx)
                    })),
                )
                .child(
                    half(
                        strip_button("strip-search", "tab-search", "Search tabs", palette),
                        Along::Row,
                        true,
                    )
                    .on_click(
                        cx.listener(|view, _, window, cx| view.toggle_tab_search(window, cx)),
                    ),
                ),
        )
}

/// A square button of the header, still to be rounded as the half of a pair that it is.
fn strip_button(
    id: &'static str,
    glyph: &'static str,
    help: &'static str,
    palette: Palette,
) -> Stateful<Div> {
    div()
        .id(id)
        .size(px(32.))
        .flex_none()
        .flex()
        .items_center()
        .justify_center()
        .bg(rgb(palette.surface))
        .cursor_pointer()
        .hover(move |style| style.bg(rgb(palette.wash)))
        .child(icon(glyph, 16., palette.ink))
        .tooltip(tip(help, palette))
}

/// The button that widens the collapsed sidebar, in it and in the flyout that opens from it.
fn expand_button(palette: Palette, cx: &Context<BrowserWindow>) -> Stateful<Div> {
    expand_tile(palette).on_click(cx.listener(|view, _, _, cx| view.toggle_rail_collapsed(cx)))
}

fn expand_tile(palette: Palette) -> Stateful<Div> {
    chrome_button("tab-expand", TILE, palette, true).tooltip(tip("Expand Tabs", palette))
}

/// The controls at the top of the collapsed sidebar and of the flyout: the one that widens the
/// sidebar, and under it Tab groups and Tab search as one pair. The room around them is the same
/// in both, so each is where it was as the sidebar widens.
fn controls(expand: impl IntoElement, groups: impl IntoElement, search: impl IntoElement) -> Div {
    div()
        .flex_none()
        .flex()
        .flex_col()
        .gap(px(STRIP_GAP))
        .px(px(RAIL_PAD))
        .pt(px(RAIL_PAD))
        .pb(px(RAIL_PAD))
        .child(expand)
        .child(
            div()
                .flex_none()
                .flex()
                .flex_col()
                .gap(px(PAIR_GAP))
                .child(groups)
                .child(search),
        )
}

/// Which way the two halves of Tab groups and Tab search lie.
#[derive(Clone, Copy)]
enum Along {
    /// Side by side: the first row of the expanded sidebar.
    Row,
    /// One under the other: the collapsed sidebar and the flyout.
    Column,
}

/// Rounds a button as one half of the pair: round on the outside, and nearly square where it meets
/// the other half, so that the two read as one control cut in two.
fn half<E: Styled>(button: E, along: Along, second: bool) -> E {
    let (round, flat) = (px(PAIR_OUTER), px(PAIR_INNER));
    let (top_left, top_right, bottom_left, bottom_right) = match (along, second) {
        (Along::Row, false) => (round, flat, round, flat),
        (Along::Row, true) => (flat, round, flat, round),
        (Along::Column, false) => (round, round, flat, flat),
        (Along::Column, true) => (flat, flat, round, round),
    };
    button
        .rounded_tl(top_left)
        .rounded_tr(top_right)
        .rounded_bl(bottom_left)
        .rounded_br(bottom_right)
}

/// A list that scrolls, and a button after its last row. While the rows are shorter than the room
/// the button follows them; when they fill it the list scrolls and the button stays in view.
fn list_then_button<E: IntoElement>(
    id: &'static str,
    rows: impl IntoIterator<Item = E>,
    button: impl IntoElement,
) -> Div {
    div()
        .flex_initial()
        .min_h_0()
        .flex()
        .flex_col()
        .child(
            div()
                .id(id)
                .flex_initial()
                .min_h_0()
                .overflow_y_scroll()
                .flex()
                .flex_col()
                .gap(px(2.))
                .children(rows),
        )
        .child(button)
}

/// The tabs above and the footer below, which stays at the foot of the sidebar however few tabs
/// there are, and does not leave it when there are many.
fn list_over_footer(list: impl IntoElement, footer: impl IntoElement) -> Div {
    div()
        .flex_1()
        .min_h_0()
        .flex()
        .flex_col()
        .justify_between()
        .child(list)
        .child(footer)
}

/// The line between the controls at the top and the tabs.
fn divider(palette: Palette) -> Div {
    div()
        .h(px(1.))
        .mx(px(RAIL_PAD))
        .flex_none()
        .bg(rgb(palette.outline))
}

/// What the expanded sidebar and the flyout hold under their controls: the workspace, the
/// favorites, the tabs with the button that opens another, and the footer.
fn body(browser: &BrowserWindow, palette: Palette, cx: &Context<BrowserWindow>) -> Div {
    div()
        .flex_1()
        .min_h_0()
        .flex()
        .flex_col()
        .gap(px(14.))
        .px(px(RAIL_PAD))
        .pt(px(12.))
        .pb(px(12.))
        .when(browser.workspace_names().count() > 1, |rail| {
            rail.child(workspace_header(browser, palette, cx))
        })
        .child(favorites(browser, palette, cx))
        .child(list_over_footer(
            tab_list(browser, palette, cx),
            footer(browser, palette, cx),
        ))
}

fn workspace_header(browser: &BrowserWindow, palette: Palette, cx: &Context<BrowserWindow>) -> Div {
    let workspace = browser.tabs.workspace();
    let name = SharedString::from(
        browser
            .workspace_names()
            .nth(workspace)
            .unwrap_or("Main")
            .to_owned(),
    );
    let count = browser.tabs.visible().filter(|tab| !tab.pinned).count();
    div()
        .h(px(34.))
        .px(px(4.))
        .flex()
        .items_center()
        .gap(px(10.))
        .flex_none()
        .child(workspace_badge(workspace, 26.))
        .child(
            div()
                .font_weight(FontWeight::BOLD)
                .text_size(px(15.))
                .child(name),
        )
        .child(
            div()
                .text_size(px(12.))
                .text_color(rgb(palette.muted))
                .child(SharedString::from(format!(
                    "{count} {}",
                    if count == 1 { "tab" } else { "tabs" }
                ))),
        )
        .child(div().flex_1())
        .child(chrome_button("more", 28., palette, true).on_click(
            cx.listener(|view, _, window, cx| view.toggle_popup(Popup::Workspaces, window, cx)),
        ))
}

/// The pinned tabs as big tiles, four to a line, ending with the tile that pins another.
fn favorites(browser: &BrowserWindow, palette: Palette, cx: &Context<BrowserWindow>) -> Div {
    let active = browser.tabs.active().map(|tab| tab.id);
    let pinned: Vec<_> = browser.tabs.visible().filter(|tab| tab.pinned).collect();
    let slots = pinned.len() + 1;
    div()
        .flex_none()
        .flex()
        .flex_col()
        .gap(px(8.))
        .children((0..slots.div_ceil(4)).map(|line| {
            div()
                .flex()
                .w_full()
                .gap(px(8.))
                .children((0..4).map(|column| {
                    let i = line * 4 + column;
                    if let Some(tab) = pinned.get(i) {
                        favorite(tab, active, browser, palette, cx).into_any_element()
                    } else if i == pinned.len() {
                        add_favorite(palette, cx).into_any_element()
                    } else {
                        div().flex_1().into_any_element()
                    }
                }))
        }))
}

/// The tabs that are not pinned, in a list that scrolls, and the button that opens another right
/// after the last of them. When the tabs fill the sidebar the list scrolls and the button stays
/// where it is.
fn tab_list(browser: &BrowserWindow, palette: Palette, cx: &Context<BrowserWindow>) -> Div {
    list_then_button(
        "vertical-tabs",
        list::sections(browser, palette, cx),
        new_tab(palette, cx),
    )
    .mb(px(8.))
}

fn add_favorite(palette: Palette, cx: &Context<BrowserWindow>) -> impl gpui::IntoElement {
    div()
        .id("pin-favorite")
        .h(px(44.))
        .flex_1()
        .min_w_0()
        .flex()
        .items_center()
        .justify_center()
        .relative()
        .rounded(px(14.))
        .cursor_pointer()
        .hover(move |style| style.bg(rgb(palette.wash)))
        .child(
            embedded("favorite-outline.svg")
                .absolute()
                .inset_0()
                .size_full()
                .object_fit(ObjectFit::Fill),
        )
        .child(icon("plus", 14., palette.muted))
        .on_click(
            cx.listener(|view, _, window, cx| view.begin_input(Popup::AddFavorite, "", window, cx)),
        )
}

/// The button that opens a tab: the whole width, after the last tab.
fn new_tab(palette: Palette, cx: &Context<BrowserWindow>) -> Stateful<Div> {
    div()
        .id("rail-new-tab")
        .mt(px(2.))
        .h(px(TAB_ROW))
        .flex_none()
        .flex()
        .items_center()
        .justify_center()
        .rounded(px(10.))
        .bg(rgb(palette.surface))
        .cursor_pointer()
        .hover(move |style| style.bg(rgb(palette.wash)))
        .child(icon("plus", 15., palette.ink))
        .tooltip(tip("New Tab", palette))
        .on_click(cx.listener(|view, _, window, cx| view.request_new_tab(window, cx)))
}

/// The panel that belongs in the sidebar, if one is open: it is not over the page, so the
/// sidebar draws it itself. `top` is where the panels that hang from the controls at the top
/// start; the others sit above the footer.
fn popup_in_rail(
    browser: &BrowserWindow,
    top: f32,
    palette: Palette,
    cx: &Context<BrowserWindow>,
) -> Option<Div> {
    browser.popup.filter(|popup| popup.in_rail()).map(|popup| {
        let panel = div().absolute().left(px(RAIL_PAD)).right(px(RAIL_PAD));
        let panel = if popup.hangs_from_top() {
            panel.top(px(top))
        } else {
            panel.bottom(px(52.))
        };
        panel.child(popup::panel(browser, popup, palette, None, cx))
    })
}

fn footer(browser: &BrowserWindow, palette: Palette, cx: &Context<BrowserWindow>) -> Div {
    let workspace = browser.tabs.workspace();
    div()
        .pt(px(6.))
        .px(px(2.))
        .flex_none()
        .flex()
        .items_center()
        .justify_between()
        .child(
            round_button("bookmark-footer", 32., palette, true)
                .child(icon("bookmark", 14., palette.muted))
                .on_click(cx.listener(|view, _, window, cx| {
                    view.toggle_popup(Popup::Bookmarks, window, cx)
                })),
        )
        .child(
            div()
                .id("workspace-footer")
                .min_w_0()
                .flex()
                .items_center()
                .gap(px(6.))
                .overflow_x_scroll()
                .children(browser.workspace_names().enumerate().map(|(index, _)| {
                    let (glyph, color) = workspace_style(index);
                    let active = index == workspace;
                    div()
                        .id(("workspace-footer-button", index))
                        .size(px(30.))
                        .flex_none()
                        .rounded_full()
                        .flex()
                        .items_center()
                        .justify_center()
                        .cursor_pointer()
                        .when(active, |button| button.bg(rgb(color)))
                        .when(!active, |button| {
                            button.hover(move |s| s.bg(rgb(palette.wash)))
                        })
                        .drag_over::<DraggedTab>(move |style, _, _, _| {
                            style.border_1().border_color(rgb(color))
                        })
                        .child(icon(
                            glyph,
                            13.,
                            if active { 0xffffff } else { palette.muted },
                        ))
                        .on_click(cx.listener(move |view, _, window, cx| {
                            view.switch_workspace(index, window, cx)
                        }))
                        .on_drop(cx.listener(move |view, dragged: &DraggedTab, window, cx| {
                            if view.tabs.move_to_workspace(dragged.0, index) {
                                view.selection_changed(window, cx);
                            }
                        }))
                }))
                .child(
                    round_button("add-workspace", 30., palette, true)
                        .child(icon("plus", 14., palette.muted))
                        .on_click(cx.listener(|view, _, window, cx| {
                            view.begin_input(Popup::AddWorkspace, "", window, cx)
                        })),
                ),
        )
        .child(
            round_button("history-footer", 32., palette, true)
                .child(icon("history", 14., palette.muted))
                .on_click(
                    cx.listener(|view, _, window, cx| {
                        view.toggle_popup(Popup::History, window, cx)
                    }),
                ),
        )
}

#[cfg(test)]
mod tests {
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
            let list = list_then_button("test-list", rows, stand_in("plus", TAB_ROW).mt(px(2.)));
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
    fn a_tab_has_its_icon_in_one_place_in_a_tile_a_row_and_a_control() {
        // The middle of a tile, which is the middle of the collapsed sidebar...
        let middle = COLLAPSED_WIDTH / 2.;
        // ...is where a row of the expanded sidebar and of the flyout has its 16 px icon, and a
        // named control too.
        assert_eq!(RAIL_PAD + ICON_INSET + 16. / 2., middle);
        assert_eq!(CONTROLS_HEIGHT, 126.);
    }
}
