use browser_core::TabId;
use gpui::{Context, Div, div, prelude::*, px, rgb};

use crate::{
    chrome::{accent, workspace_style},
    icons::icon,
    lively::Palette,
    window::BrowserWindow,
};

use super::{Popup, body, row, scroll};

pub(super) fn close_related(
    browser: &mut BrowserWindow,
    id: TabId,
    to_right: bool,
    window: &mut gpui::Window,
    cx: &mut Context<BrowserWindow>,
) {
    let tabs = browser.tabs.related_to_close(id, to_right);
    browser.activate(id, window, cx);
    for tab in tabs {
        browser.close(tab, window, cx);
    }
}

pub(super) fn workspaces(
    browser: &BrowserWindow,
    palette: Palette,
    cx: &Context<BrowserWindow>,
) -> Div {
    body("Workspaces", palette)
        .child(
            scroll("workspace-list").children(browser.workspace_names().enumerate().map(
                |(index, label)| {
                    let (glyph, _) = workspace_style(index);
                    row(("workspace", index), glyph, label.to_owned(), palette)
                        .child(div().flex_1())
                        .when(index > 0, |row| {
                            // Main keeps its name; the others are the person's own to rename.
                            let name = label.to_owned();
                            row.child(
                                div()
                                    .id(("rename-workspace", index))
                                    .p(px(4.))
                                    .rounded(px(8.))
                                    .hover(move |style| style.bg(rgb(palette.wash)))
                                    .child(icon("pencil", 13., palette.muted))
                                    .on_mouse_down(gpui::MouseButton::Left, |_, _, cx| {
                                        cx.stop_propagation()
                                    })
                                    .on_click(cx.listener(move |view, _, window, cx| {
                                        cx.stop_propagation();
                                        view.begin_input(
                                            Popup::RenameWorkspace(index),
                                            &name,
                                            window,
                                            cx,
                                        )
                                    })),
                            )
                        })
                        .when(index > 0, |row| {
                            // Its tabs are not lost: they go to Main, which the question says.
                            row.child(
                                div()
                                    .id(("remove-workspace", index))
                                    .p(px(4.))
                                    .rounded(px(8.))
                                    .hover(move |style| style.bg(rgb(palette.wash)))
                                    .child(icon("trash", 13., palette.muted))
                                    .on_mouse_down(gpui::MouseButton::Left, |_, _, cx| {
                                        cx.stop_propagation()
                                    })
                                    .on_click(cx.listener(move |view, _, window, cx| {
                                        cx.stop_propagation();
                                        view.ask_remove_workspace(index, window, cx)
                                    })),
                            )
                        })
                        .when(index == browser.tabs.workspace(), |row| {
                            row.child(icon("check", 14., accent(palette)))
                        })
                        .on_click(cx.listener(move |view, _, window, cx| {
                            view.switch_workspace(index, window, cx)
                        }))
                },
            )),
        )
        .child(
            row("create-workspace", "plus", "New Workspace…", palette).on_click(cx.listener(
                |view, _, window, cx| view.begin_input(Popup::AddWorkspace, "", window, cx),
            )),
        )
}
