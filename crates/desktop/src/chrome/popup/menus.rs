use browser_core::TabId;
use design_tokens::Tokens;
use gpui::{Context, Div, MouseButton, Stateful, div, prelude::*, px, rgb};

use crate::{
    chrome::{accent, space_ink, workspace_mark::Mark},
    icons::icon,
    lively::Palette,
    locale::t,
    window::BrowserWindow,
};

use super::{Popup, body, look::icon_row, row, scroll};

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

/// A small button in a row, that does what it says without the row doing what it does: the press
/// does not go on to the row.
fn row_button(id: (&'static str, usize), palette: Palette) -> Stateful<Div> {
    div()
        .id(id)
        .flex_none()
        .p(px(4.))
        .rounded(px(8.))
        .cursor_pointer()
        .hover(move |style| style.bg(rgb(palette.wash)))
        .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
}

/// The workspaces, each a row that goes to it: its icon, which is a button that offers others, its
/// name, the buttons that rename it and remove it, and a check on the one the tabs are in.
pub(super) fn workspaces(
    browser: &BrowserWindow,
    palette: Palette,
    cx: &Context<BrowserWindow>,
) -> Div {
    let (tokens, front) = (Tokens::of(palette.dark), browser.tabs.workspace());
    body(t("Workspaces"), palette)
        .child(
            scroll("workspace-list").children(browser.workspace_names().enumerate().map(
                |(index, label)| {
                    let mark = div()
                        .id(("workspace-icon", index))
                        .flex_none()
                        .size(px(24.))
                        // The column the icon stands in is 16, so the button is as wide as it.
                        .mx(px(-4.))
                        .flex()
                        .items_center()
                        .justify_center()
                        .rounded(px(7.))
                        .cursor_pointer()
                        .hover(move |style| style.bg(tokens.hover_ghost))
                        .child(
                            browser
                                .workspace_mark(index)
                                .element(16., space_ink(index, palette.dark)),
                        )
                        .child(browser.popup_openers.mark(Popup::WorkspaceIcon(index)))
                        .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
                        .on_click(cx.listener(move |view, _, window, cx| {
                            cx.stop_propagation();
                            view.toggle_popup(Popup::WorkspaceIcon(index), window, cx)
                        }));
                    let name = label.to_owned();
                    icon_row(("workspace", index), mark, label.to_owned(), palette)
                        .child(div().flex_1())
                        .child(
                            row_button(("rename-workspace", index), palette)
                                .child(icon("pencil", 13., palette.muted))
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
                        .when(index > 0, |row| {
                            // Its tabs are not lost: they go to Main, which the question says.
                            row.child(
                                row_button(("remove-workspace", index), palette)
                                    .child(icon("trash", 13., palette.muted))
                                    .on_click(cx.listener(move |view, _, window, cx| {
                                        cx.stop_propagation();
                                        view.ask_remove_workspace(index, window, cx)
                                    })),
                            )
                        })
                        .when(index == front, |row| {
                            row.child(icon("check", 14., accent(palette)))
                        })
                        .on_click(cx.listener(move |view, _, window, cx| {
                            view.switch_workspace(index, window, cx)
                        }))
                },
            )),
        )
        .child(
            row("create-workspace", "plus", t("New Workspace…"), palette).on_click(cx.listener(
                |view, _, window, cx| view.begin_input(Popup::AddWorkspace, "", window, cx),
            )),
        )
}

/// The choice of an icon for the workspace at `index`: the drawings and the dot of the canvas, and
/// the emoji, in a grid that scrolls; the one the workspace has now is lifted. A press on one is
/// the choice, which closes the panel. The last row gives the workspace its own icon again.
pub(super) fn workspace_icons(
    browser: &BrowserWindow,
    index: usize,
    palette: Palette,
    cx: &Context<BrowserWindow>,
) -> Div {
    let tokens = Tokens::of(palette.dark);
    let ink = space_ink(index, palette.dark);
    let chosen = browser.profile.workspace_icon(index).map(str::to_owned);
    body(t("Choose an icon"), palette)
        .child(
            scroll("workspace-icons").max_h(px(228.)).child(
                div()
                    .flex()
                    .flex_wrap()
                    .gap(px(2.))
                    .children(Mark::all().enumerate().map(|(place, mark)| {
                        let key = mark.key();
                        let picked = chosen.as_deref() == Some(key.as_str());
                        div()
                            .id(("workspace-icon-option", place))
                            .flex_none()
                            .size(px(30.))
                            .flex()
                            .items_center()
                            .justify_center()
                            .rounded(px(8.))
                            .cursor_pointer()
                            .when(picked, |cell| cell.bg(tokens.fill_hover))
                            .when(!picked, |cell| {
                                cell.hover(move |style| style.bg(tokens.hover_ghost))
                            })
                            .child(mark.element(18., ink))
                            .on_click(cx.listener(move |view, _, window, cx| {
                                view.set_workspace_icon(index, Some(&key), window, cx)
                            }))
                    })),
            ),
        )
        .child(
            row(
                "workspace-icon-default",
                "reload",
                t("Use the default icon"),
                palette,
            )
            .on_click(cx.listener(move |view, _, window, cx| {
                view.set_workspace_icon(index, None, window, cx)
            })),
        )
}
