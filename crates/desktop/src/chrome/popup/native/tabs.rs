use browser_core::{
    CONTAINERS, ClosedEntry, GroupColor, NEW_TAB, NavigationCommand, TabId, web_address,
};
use gpui::Window;

use crate::window::{BrowserWindow, context_tabs::site};

use super::{Entry, Entry::Separator};
use crate::chrome::popup::{Popup, menus::close_related};

pub(super) fn tab(browser: &BrowserWindow, id: TabId, window: &Window) -> Vec<Entry> {
    let Some(tab) = browser.tabs.iter().find(|tab| tab.id == id) else {
        return Vec::new();
    };
    let targets = browser.tabs.targets(id);
    if targets.len() > 1 {
        return selection(browser, targets);
    }
    let width = window.viewport_size().width.to_f64() as f32;
    let horizontal = browser.uses_horizontal_tabs(width);
    let host = site(&tab.address);
    let web = tab.address != NEW_TAB && web_address(&tab.address).is_some();
    let paired = browser.tabs.split_partner(id).is_some();
    let can_read = web
        && !browser.kind.is_private()
        && !browser
            .profile
            .reading_list
            .iter()
            .any(|page| page.url == tab.address);
    let workspaces = browser.workspace_names().enumerate().map(|(index, title)| {
        Entry::item(title.to_owned(), move |view, window, cx| {
            if view.tabs.move_to_workspace(id, index) {
                view.selection_changed(window, cx);
            }
            view.close_popup(window, cx);
        })
        .enabled(!tab.pinned && index != tab.workspace)
    });
    // Chrome's menu in Chrome's order, in its words for tabs that run down the side. What Sid has
    // beyond it (the workspaces, when there is more than one, and the containers) follows the
    // entries that move a tab elsewhere. Reopening and the recently closed are in the tab bar's
    // menu, and a tab's sound is muted from its speaker.
    let mut entries = vec![
        Entry::item(
            if horizontal {
                "New Tab to the Right"
            } else {
                "New Tab Below"
            },
            move |view, window, cx| view.new_tab_after(id, window, cx),
        ),
        if paired {
            Entry::item("Separate Split View", move |view, window, cx| {
                view.separate_split(id, window, cx)
            })
        } else {
            Entry::item("Add Tab to New Split View", move |view, window, cx| {
                view.dismiss_popup();
                view.toggle_popup(Popup::SplitPicker(id), window, cx);
            })
            .enabled(!tab.pinned)
        },
        Entry::item("Add Tab to New Group", move |view, window, cx| {
            view.begin_input(Popup::GroupTab(id), "", window, cx)
        })
        .enabled(!tab.pinned),
    ];
    if let Some(group) = tab.group.clone() {
        entries.push(Entry::Submenu("Tab Group", group_entries(browser, &group)));
    }
    entries.push(Entry::item(
        "Move Tab to New Window",
        move |view, window, cx| {
            view.move_tab_to_window(id, window, cx);
        },
    ));
    if browser.workspace_names().count() > 1 {
        entries.push(Entry::Submenu("Move to Workspace", workspaces.collect()));
    }
    entries.push(Entry::Submenu(
        "Container",
        container_entries(browser, vec![id]),
    ));
    entries.extend(super::send_tabs::menu(browser, &tab.address, tab.label()));
    entries.extend([
        Separator,
        Entry::item("Reload", move |view, window, cx| {
            if !view.engine.command(id, NavigationCommand::Reload) {
                view.activate(id, window, cx);
            } else {
                view.close_popup(window, cx);
            }
        })
        .shortcut("r", true, false)
        .enabled(tab.address != NEW_TAB),
        Entry::item("Duplicate", move |view, window, cx| {
            if view.tabs.duplicate(id).is_some() {
                view.selection_changed(window, cx);
            }
            view.close_popup(window, cx);
        }),
        Entry::item(
            if tab.pinned { "Unpin" } else { "Pin" },
            move |view, window, cx| {
                view.tabs.toggle_pin(id);
                view.close_popup(window, cx);
            },
        ),
        match host {
            Some(host) => Entry::item(
                if browser.profile.muted_sites.contains(&host) {
                    "Unmute Site"
                } else {
                    "Mute Site"
                },
                move |view, window, cx| view.toggle_site_mute(host, window, cx),
            ),
            None => Entry::disabled("Mute Site"),
        },
        Separator,
        Entry::item("Add Tab to Reading List", move |view, window, cx| {
            view.add_to_reading_list(id, window, cx);
        })
        .enabled(can_read),
        // Its words go to the agent with the next request; several tabs are picked first.
        Entry::item("Use as Agent Context", move |view, window, cx| {
            view.use_tabs_as_context(vec![id], window, cx)
        })
        .enabled(web && browser.uses_ai()),
        Separator,
        layout(browser, window),
        Separator,
        Entry::item("Close", move |view, window, cx| view.close(id, window, cx))
            .shortcut("w", true, false),
        Entry::item("Close Other Tabs", move |view, window, cx| {
            close_related(view, id, false, window, cx)
        })
        .enabled(!browser.tabs.related_to_close(id, false).is_empty()),
        Entry::item(
            if horizontal {
                "Close Tabs to the Right"
            } else {
                "Close Tabs Below"
            },
            move |view, window, cx| close_related(view, id, true, window, cx),
        )
        .enabled(!browser.tabs.related_to_close(id, true).is_empty()),
    ]);
    entries
}

/// The menu for a tab that is part of a multi-selection: its actions apply to every picked tab.
fn selection(browser: &BrowserWindow, ids: Vec<TabId>) -> Vec<Entry> {
    let count = ids.len();
    let first = ids[0];
    let picked = |ids: &[TabId]| -> Vec<&browser_core::Tab> {
        ids.iter()
            .filter_map(|id| browser.tabs.iter().find(|tab| tab.id == *id))
            .collect()
    };
    let tabs = picked(&ids);
    let muted = tabs.iter().all(|tab| tab.muted);
    let grouped = tabs.iter().any(|tab| tab.group.is_some());
    let pinned = tabs.iter().all(|tab| tab.pinned);
    let any_page = tabs.iter().any(|tab| tab.address != NEW_TAB);
    let can_bookmark = !browser.kind.is_private() && any_page;
    let (close, mute, ungroup, context) = (ids.clone(), ids.clone(), ids.clone(), ids.clone());
    let (to_window, duplicate, pin, reload, bookmark) = (
        ids.clone(),
        ids.clone(),
        ids.clone(),
        ids.clone(),
        ids.clone(),
    );
    vec![
        Entry::item(
            format!("Add {count} Tabs to New Group…"),
            move |view, window, cx| view.begin_input(Popup::GroupTab(first), "", window, cx),
        ),
        Entry::item("Ungroup", move |view, window, cx| {
            view.ungroup_tabs(&ungroup, window, cx)
        })
        .enabled(grouped),
        Entry::item(
            format!("Move {count} Tabs to New Window"),
            move |view, window, cx| view.move_tabs_to_window(&to_window, None, window, cx),
        ),
        Entry::Submenu("Container", container_entries(browser, ids)),
        Separator,
        Entry::item(format!("Reload {count} Tabs"), move |view, window, cx| {
            view.reload_tabs(&reload, window, cx)
        })
        .enabled(any_page),
        Entry::item(
            format!("Duplicate {count} Tabs"),
            move |view, window, cx| view.duplicate_tabs(&duplicate, window, cx),
        ),
        Entry::item(
            if pinned {
                format!("Unpin {count} Tabs")
            } else {
                format!("Pin {count} Tabs")
            },
            move |view, window, cx| view.pin_tabs(&pin, !pinned, window, cx),
        ),
        Entry::item(
            if muted {
                format!("Unmute {count} Tabs")
            } else {
                format!("Mute {count} Tabs")
            },
            move |view, window, cx| view.mute_tabs(&mute, !muted, window, cx),
        ),
        Separator,
        Entry::item(
            format!("Bookmark {count} Tabs…"),
            move |view, window, cx| view.begin_bookmark_tabs(bookmark.clone(), window, cx),
        )
        .enabled(can_bookmark),
        Entry::item("Use as Agent Context", move |view, window, cx| {
            view.use_tabs_as_context(context, window, cx)
        })
        .enabled(browser.uses_ai()),
        Separator,
        Entry::item(format!("Close {count} Tabs"), move |view, window, cx| {
            view.close_tabs(&close, window, cx)
        }),
        Entry::item("Clear Selection", |view, window, cx| {
            view.tabs.clear_selection();
            view.close_popup(window, cx);
        }),
    ]
}

/// The actions for the group a tab belongs to.
fn group_entries(browser: &BrowserWindow, group: &str) -> Vec<Entry> {
    let current = browser.tabs.group_color(group).unwrap_or_default();
    let colors = GroupColor::ALL.into_iter().map(|color| {
        let title = group.to_owned();
        Entry::item(color.name(), move |view, window, cx| {
            view.set_group_color(&title, color, window, cx)
        })
        .checked(color == current)
    });
    let (close, save, ungroup) = (group.to_owned(), group.to_owned(), group.to_owned());
    let (rename, first) = (
        group.to_owned(),
        browser.tabs.group_ids(group).first().copied(),
    );
    let private = browser.kind.is_private();
    vec![
        Entry::Submenu("Color", colors.collect()),
        Entry::item("Rename Group...", move |view, window, cx| {
            if let Some(first) = first {
                view.begin_input(Popup::RenameGroup(first), &rename, window, cx);
            }
        }),
        Separator,
        Entry::item("Close Group", move |view, window, cx| {
            view.close_group(&close, false, window, cx)
        }),
        Entry::item("Save and Close Group", move |view, window, cx| {
            view.close_group(&save, true, window, cx)
        })
        .enabled(!private),
        Entry::item("Ungroup", move |view, window, cx| {
            let ids = view.tabs.group_ids(&ungroup);
            view.ungroup_tabs(&ids, window, cx)
        }),
    ]
}

/// Where the tabs go: No Container, or one of the containers. Checked is the container the
/// first of the tabs is in.
fn container_entries(browser: &BrowserWindow, ids: Vec<TabId>) -> Vec<Entry> {
    let current = ids.first().and_then(|id| {
        browser
            .tabs
            .iter()
            .find(|tab| tab.id == *id)
            .and_then(|tab| tab.container.clone())
    });
    let (none, names) = (ids.clone(), ids);
    let mut entries = vec![
        Entry::item("No Container", move |view, window, cx| {
            view.set_tab_container(&none, None, window, cx)
        })
        .checked(current.is_none()),
    ];
    entries.extend(CONTAINERS.into_iter().map(|name| {
        let ids = names.clone();
        Entry::item(name, move |view, window, cx| {
            view.set_tab_container(&ids, Some(name), window, cx)
        })
        .checked(current.as_deref() == Some(name))
    }));
    entries
}

pub(super) fn bar(browser: &BrowserWindow, window: &Window) -> Vec<Entry> {
    // A web app's window has no tab strip: the menu of its bar is this popup's.
    if let Some(entries) = super::web_app::bar_menu(browser) {
        return entries;
    }
    let width = window.viewport_size().width.to_f64() as f32;
    let in_a_sidebar = !browser.uses_horizontal_tabs(width) && !browser.profile.hide_tabs;
    // Chrome's menu in Chrome's order: the tab and the ones closed, the bookmarks and the name of
    // the window, then how the tabs are laid out, then the task manager. What Sid has beyond it
    // sits between, and is listed only when there is something of it.
    let mut entries = vec![
        Entry::item("New Tab", BrowserWindow::new_tab).shortcut("t", true, false),
        Entry::Submenu(
            "New Tab in Container",
            CONTAINERS
                .into_iter()
                .map(|name| {
                    Entry::item(name, move |view, window, cx| {
                        view.new_container_tab(name, window, cx)
                    })
                })
                .collect(),
        ),
        reopen(browser),
        Entry::item("Bookmark All Tabs...", |view, window, cx| {
            view.begin_bookmark_tabs(Vec::new(), window, cx);
        })
        .shortcut("d", true, true)
        .enabled(
            !browser.kind.is_private() && browser.tabs.iter().any(|tab| tab.address != NEW_TAB),
        ),
        Entry::item("Name Window...", |view, window, cx| {
            let name = view.tabs.window_name().to_owned();
            view.begin_input(Popup::NameWindow, &name, window, cx);
        }),
        Separator,
        Entry::item("Search Tabs...", |view, window, cx| {
            view.begin_input(Popup::TabSearch, "", window, cx)
        })
        .shortcut("a", true, true),
    ];
    if !browser.tabs.recently_closed().is_empty() {
        entries.push(Entry::Submenu("Recently Closed", recently_closed(browser)));
    }
    if !browser.profile.saved_groups.is_empty() {
        entries.push(Entry::Submenu("Saved Groups", saved_groups(browser)));
    }
    if browser.uses_ai() {
        entries.push(
            Entry::item("Group Tabs with AI", |view, window, cx| {
                view.group_tabs_with_ai(window, cx)
            })
            .enabled(
                browser
                    .tabs
                    .visible()
                    .filter(|tab| !tab.pinned && tab.group.is_none())
                    .count()
                    > 1,
            ),
        );
    }
    entries.push(Separator);
    entries.push(layout(browser, window));
    if in_a_sidebar {
        entries.push(collapse(browser));
        if browser.profile.collapse_tabs {
            entries.push(auto_expand(browser));
        }
    }
    entries.extend([
        Separator,
        Entry::item("Task Manager", BrowserWindow::show_task_manager)
            .shortcut("\u{1b}", false, true),
    ]);
    entries
}

fn reopen(browser: &BrowserWindow) -> Entry {
    Entry::item("Reopen Closed Tab", BrowserWindow::reopen_tab)
        .shortcut("t", true, true)
        .enabled(browser.tabs.can_reopen())
}

/// The newest twelve entries of the recently closed list, newest first.
fn recently_closed(browser: &BrowserWindow) -> Vec<Entry> {
    let entries: Vec<Entry> = browser
        .tabs
        .recently_closed()
        .iter()
        .enumerate()
        .rev()
        .take(12)
        .map(|(index, entry)| {
            let label = match entry {
                ClosedEntry::Tab(_) => entry.label().to_owned(),
                ClosedEntry::Group { tabs, .. } => {
                    format!("{} ({} tabs)", entry.label(), tabs.len())
                }
            };
            Entry::item(label, move |view, window, cx| {
                view.reopen_closed(index, window, cx)
            })
        })
        .collect();
    if entries.is_empty() {
        vec![Entry::disabled("No Recently Closed Tabs")]
    } else {
        entries
    }
}

/// Saved groups open again in this window, and can be deleted.
fn saved_groups(browser: &BrowserWindow) -> Vec<Entry> {
    if browser.profile.saved_groups.is_empty() {
        return vec![Entry::disabled("No Saved Groups")];
    }
    let mut entries: Vec<Entry> = browser
        .profile
        .saved_groups
        .iter()
        .enumerate()
        .map(|(index, group)| {
            Entry::item(
                format!("{} ({} tabs)", group.title, group.tabs.len()),
                move |view, window, cx| view.open_saved_group(index, window, cx),
            )
        })
        .collect();
    entries.push(Separator);
    entries.push(Entry::Submenu(
        "Delete Saved Group",
        browser
            .profile
            .saved_groups
            .iter()
            .enumerate()
            .map(|(index, group)| {
                Entry::item(group.title.clone(), move |view, window, cx| {
                    view.delete_saved_group(index, window, cx)
                })
            })
            .collect(),
    ));
    entries
}

/// Narrows the sidebar to its icons, or widens it again. It is offered only while the tabs are in
/// a sidebar that is not hidden.
fn collapse(browser: &BrowserWindow) -> Entry {
    Entry::item(
        if browser.profile.collapse_tabs {
            "Expand Tabs"
        } else {
            "Collapse Tabs"
        },
        |view, _, cx| view.toggle_rail_collapsed(cx),
    )
}

/// Whether the collapsed sidebar opens over the page while the pointer rests on it: Chrome's
/// "auto expanding tabs". It is offered only while the sidebar is collapsed.
fn auto_expand(browser: &BrowserWindow) -> Entry {
    Entry::item(
        if browser.profile.auto_expand_tabs {
            "Turn off Auto Expanding Tabs"
        } else {
            "Turn on Auto Expanding Tabs"
        },
        |view, _, cx| view.toggle_auto_expand(cx),
    )
}

fn layout(browser: &BrowserWindow, window: &Window) -> Entry {
    let width = window.viewport_size().width.to_f64() as f32;
    let horizontal = browser.uses_horizontal_tabs(width);
    let label = if horizontal {
        "Show Tabs Vertically"
    } else {
        "Show Tabs Horizontally"
    };
    Entry::item(label, move |view, window, cx| {
        view.profile.horizontal_tabs = !horizontal;
        view.profile.hide_tabs = false;
        view.save_profile();
        view.close_popup(window, cx);
    })
}
