//! The body of the expanded sidebar and the flyout, and the panels that hang in it.

use std::time::Duration;

use gpui::{Animation, AnimationExt as _};

use super::*;

/// What the expanded sidebar and the flyout hold under their controls, as it slides in from the
/// side the person swiped from after a switch of workspace.
pub(super) fn body(
    browser: &BrowserWindow,
    palette: Palette,
    cx: &Context<BrowserWindow>,
) -> impl IntoElement {
    let rows = body_rows(browser, palette, cx);
    match browser.workspace_swipe.slide() {
        0 => rows.into_any_element(),
        direction => div()
            .relative()
            .flex_1()
            .min_h_0()
            .flex()
            .flex_col()
            .child(rows)
            .with_animation(
                ("workspace-slide", browser.tabs.workspace()),
                Animation::new(Duration::from_millis(220)).with_easing(|t| 1. - (1. - t).powi(3)),
                move |body, t| {
                    body.left(px(f32::from(direction) * SLIDE * (1. - t)))
                        .opacity(0.25 + 0.75 * t)
                },
            )
            .into_any_element(),
    }
}

/// How far the body of the sidebar starts from its place when it slides in.
const SLIDE: f32 = 24.;

/// What the expanded sidebar and the flyout hold under their controls: the workspace, the
/// favorites, the tabs with the button that opens another, and the footer.
fn body_rows(browser: &BrowserWindow, palette: Palette, cx: &Context<BrowserWindow>) -> Div {
    div()
        .flex_1()
        .min_h_0()
        .flex()
        .flex_col()
        .gap(px(BODY_GAP))
        .px(px(RAIL_PAD))
        .pt(px(BODY_PAD))
        .pb(px(BODY_PAD))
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
        .h(px(WORKSPACE_ROW))
        .px(px(4.))
        .flex()
        .items_center()
        .gap(px(10.))
        .flex_none()
        .child(
            // The workspace and what is left of the row are a place to take the window by.
            drag_handle()
                .h_full()
                .flex_1()
                .flex()
                .items_center()
                .gap(px(10.))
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
                ),
        )
        .child(
            chrome_button("more", 28., palette, true)
                .child(browser.popup_openers.mark(Popup::Workspaces))
                .on_click(cx.listener(|view, _, window, cx| {
                    view.toggle_popup(Popup::Workspaces, window, cx)
                })),
        )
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
        .gap(px(FAVORITE_GAP))
        .children((0..slots.div_ceil(4)).map(|line| {
            div()
                .flex()
                .w_full()
                .gap(px(FAVORITE_GAP))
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
    let rects = &browser.tab_drag.rects;
    rects.note_scroller(&browser.tab_drag.rail_scroll);
    list_then_button(
        "vertical-tabs",
        list::sections(browser, palette, cx),
        new_tab(palette, cx),
        &browser.tab_drag.rail_scroll,
    )
    .child(rects.viewport().absolute().size_full())
    .mb(px(8.))
}

fn add_favorite(palette: Palette, cx: &Context<BrowserWindow>) -> impl gpui::IntoElement {
    div()
        .id("pin-favorite")
        .h(px(FAVORITE_ROW))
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
        .tooltip(tip(t("New Tab"), palette))
        .on_click(cx.listener(|view, _, window, cx| view.request_new_tab(window, cx)))
}

/// The panel that belongs in the sidebar, if one is open: it is not over the page, so the
/// sidebar draws it itself. `line` is how far down the line under the controls at the top is.
/// Panels hang from what opens them: Tab groups and Tab search from the controls above that line,
/// the workspaces from the row of the workspace under it, which has the button for them, and the
/// panel that pins a favorite from the favorites. The others open from the footer, and sit above
/// it.
pub(super) fn popup_in_rail(
    browser: &BrowserWindow,
    line: f32,
    palette: Palette,
    cx: &Context<BrowserWindow>,
) -> Option<Div> {
    browser.popup.filter(|popup| popup.in_rail()).map(|popup| {
        let panel = div().absolute().left(px(RAIL_PAD)).right(px(RAIL_PAD));
        let panel = match panel_top(popup, line, Rows::of(browser)) {
            Some(top) => panel.top(px(top)),
            None => panel.bottom(px(52.)),
        };
        panel.child(popup::panel(browser, popup, palette, None, cx))
    })
}

/// What the body holds above the tabs, as far as where the panels that open from it hang goes.
#[derive(Clone, Copy)]
pub(super) struct Rows {
    /// The workspace row, which there is only with more than one workspace.
    pub(super) workspace: bool,
    /// How many lines of favorites there are, the one with the tile that pins another included.
    pub(super) favorite_lines: usize,
}

impl Rows {
    fn of(browser: &BrowserWindow) -> Self {
        let pinned = browser.tabs.visible().filter(|tab| tab.pinned).count();
        Self {
            workspace: browser.workspace_names().count() > 1,
            favorite_lines: (pinned + 1).div_ceil(4),
        }
    }

    /// How far down the body the workspace row ends.
    fn workspace_end(self) -> f32 {
        BODY_PAD + WORKSPACE_ROW
    }

    /// How far down the body the favorites end.
    fn favorites_end(self) -> f32 {
        let start = BODY_PAD
            + if self.workspace {
                WORKSPACE_ROW + BODY_GAP
            } else {
                0.
            };
        let lines = self.favorite_lines as f32;
        start + lines * FAVORITE_ROW + (lines - 1.) * FAVORITE_GAP
    }
}

/// How far down a panel starts, when it hangs from something at the top of the sidebar, with the
/// line under the controls `line` down: Tab groups and Tab search from the controls, the
/// workspaces from their row, and the tile that pins a favorite from the favorites, each right
/// under what has the button that opens it.
pub(super) fn panel_top(popup: Popup, line: f32, rows: Rows) -> Option<f32> {
    // The body starts under the line, which is a pixel thick.
    let body = line + 1.;
    if popup.hangs_from_top() {
        Some(line + PANEL_GAP)
    } else {
        match popup {
            Popup::Workspaces => Some(body + rows.workspace_end() + PANEL_GAP),
            Popup::AddFavorite => Some(body + rows.favorites_end() + PANEL_GAP),
            _ => None,
        }
    }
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
                            // The tabs dragged are this one, or the picked ones when it is one of them.
                            view.tab_drop_taken();
                            let mut moved = false;
                            for id in view.tabs.targets(dragged.0) {
                                moved |= view.tabs.move_to_workspace(id, index);
                            }
                            if moved {
                                view.selection_changed(window, cx);
                            }
                        }))
                }))
                .child(
                    round_button("add-workspace", 30., palette, true)
                        .child(icon("plus", 14., palette.muted))
                        .child(browser.popup_openers.mark(Popup::AddWorkspace))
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
