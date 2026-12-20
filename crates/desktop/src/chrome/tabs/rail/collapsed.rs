//! The collapsed sidebar: a narrow column of icons under the toolbar.
//!
//! From the top: the button that widens it, Tab search, a line, the pinned tabs as tiles, each
//! tab as a tile with its icon, and the button that opens a tab. The tiles are the sizes of the
//! rows the flyout opens with, so each icon stays where it is as the sidebar widens.

use std::collections::HashSet;

use browser_core::{GroupColor, Tab};
use design_tokens::{Fills, Tokens, shadow};
use gpui::{AnyElement, Context, Div, SharedString, Stateful, div, prelude::*, px, rgb};

use crate::{
    chrome::{COLLAPSED_WIDTH, GUTTER, KeepsPress, RAIL_PAD, drag_under, popup::Popup, space_ink},
    icons::icon,
    lively::Palette,
    locale::t,
    sidebar::composer::tip,
    window::{BrowserWindow, tab_drag::Axis, workspace_swipe},
};

use super::{
    super::{Skin, VisualTab, audio_button, hue, list_spaces, tab_control, tab_icon},
    STRIP_ROW, TAB_ROW, TILE, controls, divider, expand_button, list_over_footer, list_then_button,
};

pub(crate) fn collapsed(
    browser: &BrowserWindow,
    palette: Palette,
    cx: &Context<BrowserWindow>,
) -> Stateful<Div> {
    let active = browser.tabs.active().map(|tab| tab.id);
    let pinned: Vec<_> = browser.tabs.visible().filter(|tab| tab.pinned).collect();
    let many_workspaces = browser.workspace_names().count() > 1;
    browser
        .tab_drag
        .rects
        .note_scroller(&browser.tab_drag.collapsed_scroll);
    div()
        .id("collapsed-rail")
        .relative()
        .w(px(COLLAPSED_WIDTH))
        .h_full()
        .flex_none()
        .flex()
        .flex_col()
        .child(browser.tab_drag.rects.strip().absolute().size_full())
        .child(workspace_swipe::watch(cx))
        // What the sidebar leaves empty moves the window, as in the expanded sidebar.
        .child(drag_under())
        .on_hover(cx.listener(|view, hovered, window, cx| view.hover_rail(*hovered, window, cx)))
        .on_mouse_down(
            gpui::MouseButton::Right,
            cx.listener(|view, event: &gpui::MouseDownEvent, window, cx| {
                view.show_context(Popup::TabBar, event.position, window, cx);
            }),
        )
        .child(controls(
            expand_button(palette, cx),
            strip_tile("tile-search", "tab-search", "Search tabs", palette)
                .child(browser.popup_openers.mark(Popup::TabSearch))
                .keeps_press()
                .on_click(cx.listener(|view, _, window, cx| view.toggle_tab_search(window, cx))),
        ))
        .child(divider(palette))
        .child(
            div()
                .flex_1()
                .min_h_0()
                .flex()
                .flex_col()
                .px(px(RAIL_PAD))
                .pt(px(RAIL_PAD))
                .pb(px(GUTTER))
                .when(!pinned.is_empty(), |rail| {
                    rail.child(
                        div()
                            .flex_none()
                            .flex()
                            .flex_col()
                            .gap(px(6.))
                            .mb(px(RAIL_PAD))
                            .children(
                                pinned.iter().map(|tab| {
                                    pin_tile(tab, active, browser, palette, cx).keeps_press()
                                }),
                            ),
                    )
                })
                .child(list_over_footer(
                    list_then_button(
                        "collapsed-tabs",
                        tiles(browser, palette, cx),
                        new_tab_tile(palette, cx),
                        &browser.tab_drag.collapsed_scroll,
                    )
                    .child(browser.tab_drag.rects.viewport().absolute().size_full())
                    .keeps_press(),
                    // The workspace the tabs are in, when there is more than one.
                    div().flex_none().when(many_workspaces, |foot| {
                        foot.child(workspace_tile(browser, palette, cx).keeps_press())
                    }),
                )),
        )
}

/// Tab search: a tile, which is a row in the flyout.
pub(super) fn strip_tile(
    id: &'static str,
    glyph: &'static str,
    help: &'static str,
    palette: Palette,
) -> Stateful<Div> {
    let fills = Fills::of(palette.dark);
    div()
        .id(id)
        .w(px(TILE))
        .h(px(STRIP_ROW))
        .flex_none()
        .flex()
        .items_center()
        .justify_center()
        .rounded(px(10.))
        .cursor_pointer()
        .hover(move |style| style.bg(fills.ghost))
        .child(icon(glyph, 16., palette.icon))
        .tooltip(tip(t(help), palette))
}

/// A pinned tab, as a tile as big as the sidebar has room for.
fn pin_tile(
    tab: &Tab,
    active: Option<browser_core::TabId>,
    browser: &BrowserWindow,
    palette: Palette,
    cx: &Context<BrowserWindow>,
) -> Stateful<Div> {
    let selected = Some(tab.id) == active;
    tab_control(
        tab,
        selected,
        false,
        browser.tab_look(tab.id, Axis::Down),
        Skin::tile(12., palette),
        palette,
        cx,
    )
    .w(px(TILE))
    .h(px(TILE))
    .flex_none()
    .justify_center()
    .when(selected, |tile| {
        tile.shadow(shadow(Tokens::of(palette.dark).row_edge))
    })
    .child(tab_icon(tab, browser, 20., palette.ink, palette, false))
}

/// Each tab that is not pinned. A group that is folded is one tile, and the others are marked by
/// their group's color.
fn tiles(
    browser: &BrowserWindow,
    palette: Palette,
    cx: &Context<BrowserWindow>,
) -> Vec<AnyElement> {
    let show_ring = browser.profile.preferences.performance.show_inactive_ring;
    let slots: Vec<_> = browser
        .tab_transitions
        .iter()
        .filter(|slot| !slot.tab.pinned)
        .collect();
    let mut folded = HashSet::new();
    let mut tiles = Vec::new();
    for slot in &slots {
        match slot.tab.group.as_deref() {
            Some(group) if browser.tabs.group_collapsed(group) => {
                if folded.insert(group) {
                    tiles.push(group_tile(group, &slots, palette, cx).into_any_element());
                }
            }
            _ => tiles.push(tile(slot, browser, show_ring, palette, cx).into_any_element()),
        }
    }
    tiles
}

fn tile(
    slot: &VisualTab,
    browser: &BrowserWindow,
    show_ring: bool,
    palette: Palette,
    cx: &Context<BrowserWindow>,
) -> Div {
    let tab = &slot.tab;
    let selected = slot.selected;
    let control = tab_control(
        tab,
        selected,
        slot.closing,
        browser.tab_look(tab.id, Axis::Down),
        Skin::card(10., palette),
        palette,
        cx,
    )
    .w(px(TILE))
    .h(px(TAB_ROW))
    .flex_none()
    .justify_center()
    .when(selected, |tile| {
        tile.shadow(shadow(Tokens::of(palette.dark).row_edge))
    })
    .child(tab_icon(
        tab,
        browser,
        16.,
        palette.muted,
        palette,
        show_ring,
    ))
    .when(tab.group.is_some(), |tile| {
        tile.child(
            div()
                .absolute()
                .left(px(0.))
                .top(px(9.))
                .bottom(px(9.))
                .w(px(3.))
                .rounded_full()
                .bg(rgb(crate::chrome::plain(
                    hue(tab.group_color).tone(palette.dark).icon,
                ))),
        )
    })
    .when(tab.audible || tab.muted, |tile| {
        tile.child(
            div()
                .absolute()
                .right(px(1.))
                .bottom(px(1.))
                .child(audio_button(tab, palette, cx)),
        )
    });
    // A tab that opens or closes grows or shrinks into its place, as it does in a row.
    div()
        .h(px(TAB_ROW * slot.extent))
        .flex_none()
        .when(slot.extent < 1., |clip| {
            clip.overflow_hidden().opacity(slot.extent)
        })
        .child(control)
}

/// A folded group: one tile with the group's color. A click unfolds it.
fn group_tile(
    name: &str,
    slots: &[&VisualTab],
    palette: Palette,
    cx: &Context<BrowserWindow>,
) -> Stateful<Div> {
    let members = || {
        slots
            .iter()
            .filter(|slot| slot.tab.group.as_deref() == Some(name))
    };
    let color = members()
        .next()
        .map_or(GroupColor::default(), |slot| slot.tab.group_color);
    let selected = members().any(|slot| slot.selected && !slot.closing);
    let count = members().filter(|slot| !slot.closing).count();
    let label = SharedString::from(name.to_owned());
    let toggled = name.to_owned();
    let (tokens, fills) = (Tokens::of(palette.dark), Fills::of(palette.dark));
    div()
        .id(label.clone())
        .w(px(TILE))
        .h(px(TAB_ROW))
        .flex_none()
        .flex()
        .items_center()
        .justify_center()
        .rounded(px(10.))
        .cursor_pointer()
        .when(selected, |tile| {
            tile.bg(tokens.card).shadow(shadow(tokens.row_edge))
        })
        .when(!selected, |tile| {
            tile.hover(move |style| style.bg(fills.tab_wash))
        })
        .child(
            div()
                .size(px(14.))
                .rounded_full()
                .bg(rgb(crate::chrome::plain(
                    hue(color).tone(palette.dark).icon,
                ))),
        )
        .tooltip(tip(format!("{label} · {count}"), palette))
        .on_click(cx.listener(move |view, _, _, cx| {
            view.tabs.toggle_group(&toggled);
            cx.notify();
        }))
}

/// The button that opens a tab.
fn new_tab_tile(palette: Palette, cx: &Context<BrowserWindow>) -> Stateful<Div> {
    let fills = Fills::of(palette.dark);
    div()
        .id("collapsed-new-tab")
        .mt(px(2.))
        .w(px(TILE))
        .h(px(TAB_ROW))
        .flex_none()
        .flex()
        .items_center()
        .justify_center()
        .rounded(px(10.))
        .cursor_pointer()
        .hover(move |style| style.bg(fills.tab_wash))
        .child(icon("plus", 16., palette.muted))
        .tooltip(tip(t("New Tab"), palette))
        .on_click(cx.listener(|view, _, window, cx| view.request_new_tab(window, cx)))
}

/// With more than one workspace, the one the tabs belong to, at the foot of the sidebar. A click
/// opens the list of workspaces in the flyout.
fn workspace_tile(
    browser: &BrowserWindow,
    palette: Palette,
    cx: &Context<BrowserWindow>,
) -> Stateful<Div> {
    let workspace = browser.tabs.workspace();
    let name = browser
        .workspace_names()
        .nth(workspace)
        .unwrap_or("Main")
        .to_owned();
    let ink = space_ink(workspace, palette.dark);
    let fills = Fills::of(palette.dark);
    div()
        .id("rail-workspace")
        .w(px(TILE))
        .h(px(TILE))
        .flex_none()
        .flex()
        .items_center()
        .justify_center()
        .rounded(px(10.))
        .cursor_pointer()
        .hover(move |style| style.bg(fills.ghost))
        .child(browser.workspace_mark(workspace).element(16., ink))
        .child(browser.popup_openers.mark(Popup::Workspaces))
        .tooltip(tip(name, palette))
        .on_mouse_down(gpui::MouseButton::Right, list_spaces(cx))
        .on_click(
            cx.listener(|view, _, window, cx| view.toggle_popup(Popup::Workspaces, window, cx)),
        )
}
