use browser_core::{GroupColor, TabId};
use gpui::{Context, Div, div, prelude::*, px, rgb};

use crate::{
    chrome::{accent, tabs::group_tone, workspace_style},
    icons::icon,
    lively::Palette,
    window::BrowserWindow,
};

use super::{Popup, body, detail, icon_row, row, scroll};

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

/// The groups of tabs. A click on one open in this workspace goes to it, and a click on a saved
/// one opens it again; a tab can be put in a new group from here too.
pub(super) fn tab_groups(
    browser: &BrowserWindow,
    palette: Palette,
    cx: &Context<BrowserWindow>,
) -> Div {
    let open = open_groups(browser);
    let saved = &browser.profile.saved_groups;
    let target = browser
        .tabs
        .active()
        .filter(|tab| !tab.pinned)
        .map(|tab| tab.id);
    let dot = |color: GroupColor| {
        div()
            .size(px(10.))
            .flex_none()
            .rounded_full()
            .bg(rgb(group_tone(color)))
    };
    let mut panel = body("Tab Groups", palette);
    if open.is_empty() && saved.is_empty() {
        panel = panel.child(detail(
            "No groups yet. A group keeps related tabs together.",
            palette,
        ));
    }
    if !open.is_empty() {
        panel = panel.child(detail("In this workspace", palette)).child(
            scroll("open-groups").children(open.into_iter().enumerate().map(
                |(index, (name, color, count))| {
                    let label = format!("{name} · {count}");
                    icon_row(("open-group", index), dot(color), label, palette).on_click(
                        cx.listener(move |view, _, window, cx| {
                            if view.tabs.group_collapsed(&name) {
                                view.tabs.toggle_group(&name);
                            }
                            if let Some(id) = view.tabs.group_ids(&name).first().copied() {
                                view.activate(id, window, cx);
                            }
                            view.close_popup(window, cx);
                        }),
                    )
                },
            )),
        );
    }
    if !saved.is_empty() {
        panel = panel
            .child(detail("Saved", palette))
            .child(
                scroll("saved-groups").children(saved.iter().enumerate().map(|(index, group)| {
                    let label = format!("{} · {}", group.title, group.tabs.len());
                    icon_row(("saved-group", index), dot(group.color), label, palette).on_click(
                        cx.listener(move |view, _, window, cx| {
                            view.open_saved_group(index, window, cx)
                        }),
                    )
                })),
            );
    }
    panel.when_some(target, |panel, id| {
        panel.child(
            row("new-group", "plus", "Add This Tab to a New Group…", palette).on_click(
                cx.listener(move |view, _, window, cx| {
                    view.begin_input(Popup::GroupTab(id), "", window, cx)
                }),
            ),
        )
    })
}

/// The groups with tabs in this workspace, in the order of their first tab: the name, the
/// color, and how many tabs.
fn open_groups(browser: &BrowserWindow) -> Vec<(String, GroupColor, usize)> {
    let mut groups: Vec<(String, GroupColor, usize)> = Vec::new();
    for tab in browser.tabs.visible().filter(|tab| !tab.pinned) {
        let Some(group) = tab.group.as_deref() else {
            continue;
        };
        match groups.iter_mut().find(|(name, ..)| name == group) {
            Some((.., count)) => *count += 1,
            None => groups.push((group.to_owned(), tab.group_color, 1)),
        }
    }
    groups
}
