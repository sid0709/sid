use gpui::{Context, Div, FontWeight, ObjectFit, SharedString, Window, div, prelude::*, px, rgb};

use crate::{
    chrome::{
        TABS_WIDTH, drag_region,
        popup::{self, Popup},
        window_inset, workspace_style,
    },
    icons::{embedded, icon},
    lively::Palette,
    toolbar::{chrome_button, round_button},
    window::BrowserWindow,
};

use super::{DraggedTab, favorite, list, workspace_badge};

pub(crate) fn vertical(
    browser: &BrowserWindow,
    width: f32,
    palette: Palette,
    window: &Window,
    cx: &Context<BrowserWindow>,
) -> Div {
    let workspace = browser.tabs.workspace();
    let name = SharedString::from(
        browser
            .workspace_names()
            .nth(workspace)
            .unwrap_or("Main")
            .to_owned(),
    );
    let active = browser.tabs.active().map(|tab| tab.id);
    let count = browser.tabs.visible().filter(|tab| !tab.pinned).count();
    let pinned: Vec<_> = browser.tabs.visible().filter(|tab| tab.pinned).collect();
    let slots = pinned.len() + 1;
    let favorites = (0..slots.div_ceil(4)).map(|line| {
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
    });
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
                .child(
                    div()
                        .flex_1()
                        .min_h_0()
                        .flex()
                        .flex_col()
                        .gap(px(14.))
                        .pl(px(12.))
                        .pr(px(8.))
                        .pb(px(12.))
                        .when(browser.workspace_names().count() > 1, |rail| {
                            rail.child(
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
                                        cx.listener(|view, _, window, cx| {
                                            view.toggle_popup(Popup::Workspaces, window, cx)
                                        }),
                                    )),
                            )
                        })
                        .child(
                            div()
                                .flex_none()
                                .flex()
                                .flex_col()
                                .gap(px(8.))
                                .children(favorites),
                        )
                        .child(
                            div()
                                .id("vertical-tabs")
                                .flex_1()
                                .min_h_0()
                                .overflow_y_scroll()
                                .flex()
                                .flex_col()
                                .gap(px(2.))
                                .child(new_tab(palette, cx))
                                .children(list::sections(browser, palette, cx)),
                        )
                        .child(footer(browser, palette, cx)),
                )
                .when_some(
                    browser.popup.filter(|popup| popup.in_rail()),
                    |rail, popup| {
                        rail.child(
                            div()
                                .absolute()
                                .left(px(12.))
                                .right(px(8.))
                                .bottom(px(52.))
                                .child(popup::panel(browser, popup, palette, None, cx)),
                        )
                    },
                ),
        )
}

fn header(
    browser: &BrowserWindow,
    window: &Window,
    palette: Palette,
    cx: &Context<BrowserWindow>,
) -> Div {
    div()
        .h(px(56.))
        .flex_none()
        .flex()
        .items_center()
        .gap(px(4.))
        .child(drag_region(window_inset(window)))
        .child(
            chrome_button("rail", 34., palette, true)
                .on_click(cx.listener(|view, _, _, cx| view.toggle_rail(cx))),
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

fn new_tab(palette: Palette, cx: &Context<BrowserWindow>) -> impl gpui::IntoElement {
    div()
        .id("rail-new-tab")
        .h(px(34.))
        .flex_none()
        .flex()
        .items_center()
        .gap(px(10.))
        .px(px(10.))
        .rounded(px(10.))
        .text_size(px(13.))
        .text_color(rgb(palette.muted))
        .font_weight(FontWeight::MEDIUM)
        .cursor_pointer()
        .hover(move |style| style.bg(rgb(palette.wash)))
        .on_click(cx.listener(|view, _, window, cx| view.request_new_tab(window, cx)))
        .child(icon("plus", 14., palette.muted))
        .child("New Tab")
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
