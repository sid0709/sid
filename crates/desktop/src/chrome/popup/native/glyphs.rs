//! The icon a row of a context menu has when the window draws the menu itself, as the canvas gives
//! its rows an icon in a column of 16: found from the row's English title, before it is put in the
//! language of the menus. A row that has none keeps the column empty, so the words line up.

/// The icon of the row called `title`, if the canvas would give it one.
pub(super) fn of(title: &str) -> Option<&'static str> {
    Some(match title {
        "New Tab" | "New Tab to the Right" | "New Tab Below" | "New Tab in Group" => "menu-new-tab",
        "Reload" => "reload",
        "Duplicate" => "copy",
        "Pin Tab" | "Unpin Tab" | "Pin" | "Unpin" => "menu-pin",
        "Add Tab to New Group" | "Tab Group" => "tab-groups",
        "Rename Group..." | "Name Window..." => "menu-pencil",
        "Save and Close Group" | "Saved Groups" => "menu-archive",
        "Move Tab to New Window" => "menu-new-window",
        "Move to Workspace" => "menu-spaces",
        "Add Tab to New Split View"
        | "Add Tabs to New Split View"
        | "Separate Split View"
        | "Swap Split View Sides" => "menu-split",
        "Add Tab to Reading List" => "menu-reading",
        "Bookmark All Tabs..." => "menu-bookmark",
        "Close" | "Close Tab" | "Close Group" | "Close Other Tabs" | "Close Tabs to the Right" => {
            "menu-close"
        }
        "Reopen Closed Tab" | "Recently Closed" => "menu-history",
        "Group Tabs with AI" | "Use as Agent Context" => "menu-agent",
        "Search Tabs..." => "tab-search",
        "Task Manager" => "cpu",
        "Copy Address" | "Copy Link" => "menu-link",
        _ => return None,
    })
}

/// Whether the row ends something for good, which the canvas draws in red: the tab itself.
pub(super) fn is_destructive(title: &str) -> bool {
    matches!(title, "Close" | "Close Tab")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_rows_the_canvas_draws_have_their_icons_and_only_closing_the_tab_is_red() {
        assert_eq!(of("Duplicate"), Some("copy"));
        assert_eq!(of("Pin Tab"), Some("menu-pin"));
        assert_eq!(of("Move to Workspace"), Some("menu-spaces"));
        // A row with a name that is the person's own has no icon.
        assert_eq!(of("My workspace"), None);
        assert!(is_destructive("Close"));
        assert!(!is_destructive("Close Other Tabs"));
        assert!(!is_destructive("Duplicate"));
    }
}
