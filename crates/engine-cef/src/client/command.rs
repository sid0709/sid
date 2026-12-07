//! Chrome's own commands in a page of Chrome style (`CefCommandHandler`, which is called for Chrome
//! style only). Sid owns tabs and windows, so the commands that make, close or choose them are
//! answered here and never run Chrome's way: Chrome would open a window of its own for a new tab.

use std::{ffi::CString, sync::OnceLock};

use browser_core::{BrowserShortcut, EngineEvent};
use cef::{
    Browser, CommandHandler, ImplCommandHandler, WindowOpenDisposition, WrapCommandHandler,
    rc::Rc as _, wrap_command_handler,
};

use super::Events;

/// What Sid does for a Chrome command, by the command's name in `cef_command_ids.h`. A command
/// named here is never run by Chromium.
const OWNED: &[(&str, Option<BrowserShortcut>)] = &[
    ("IDC_NEW_TAB", Some(BrowserShortcut::NewTab)),
    ("IDC_NEW_WINDOW", Some(BrowserShortcut::NewWindow)),
    ("IDC_NEW_INCOGNITO_WINDOW", Some(BrowserShortcut::Incognito)),
    ("IDC_CLOSE_TAB", Some(BrowserShortcut::CloseTab)),
    ("IDC_CLOSE_WINDOW", Some(BrowserShortcut::CloseWindow)),
    ("IDC_RESTORE_TAB", Some(BrowserShortcut::ReopenTab)),
    ("IDC_SELECT_NEXT_TAB", Some(BrowserShortcut::NextTab)),
    (
        "IDC_SELECT_PREVIOUS_TAB",
        Some(BrowserShortcut::PreviousTab),
    ),
    ("IDC_FOCUS_LOCATION", Some(BrowserShortcut::Address)),
    // Find is Sid's own bar over the page: Chrome's would open in a toolbar-less window that has
    // none, and the keys would go to it and nowhere.
    ("IDC_FIND", Some(BrowserShortcut::Find)),
    ("IDC_SHOW_HISTORY", Some(BrowserShortcut::History)),
    ("IDC_OPTIONS", Some(BrowserShortcut::Settings)),
    ("IDC_BOOKMARK_THIS_TAB", Some(BrowserShortcut::Bookmark)),
    (
        "IDC_BOOKMARK_ALL_TABS",
        Some(BrowserShortcut::BookmarkAllTabs),
    ),
    ("IDC_SHOW_BOOKMARK_BAR", Some(BrowserShortcut::BookmarksBar)),
    ("IDC_TASK_MANAGER", Some(BrowserShortcut::TaskManager)),
    // The rest of Chrome's window and tab management: Sid has no counterpart, and Chromium
    // must not make windows of its own.
    ("IDC_EXIT", None),
    ("IDC_SELECT_LAST_TAB", None),
    ("IDC_MOVE_TAB_NEXT", None),
    ("IDC_MOVE_TAB_PREVIOUS", None),
    ("IDC_DUPLICATE_TAB", None),
    ("IDC_WINDOW_MUTE_SITE", None),
    ("IDC_NEW_WINDOW_FOR_PROFILE", None),
    ("IDC_SHOW_AS_TAB", None),
    ("IDC_MINIMIZE_WINDOW", None),
    ("IDC_FULLSCREEN", None),
];

/// The numeric ids of `OWNED` in this build of Chromium, which changes them from version to
/// version: `cef_id_for_command_id_name` is the version-safe way to know them. A name this build
/// does not know is left out.
fn owned() -> &'static [(i32, Option<BrowserShortcut>)] {
    static IDS: OnceLock<Vec<(i32, Option<BrowserShortcut>)>> = OnceLock::new();
    IDS.get_or_init(|| {
        OWNED
            .iter()
            .filter_map(|(name, shortcut)| {
                let name = CString::new(*name).ok()?;
                // SAFETY: `name` is a C string that lives for the call.
                let id = unsafe { cef::sys::cef_id_for_command_id_name(name.as_ptr()) };
                (id >= 0).then_some((id, *shortcut))
            })
            .collect()
    })
}

/// Chrome's command `command_id` as Sid's: `Some(shortcut)` for what Sid does with it, `None`
/// for a command Sid leaves to Chrome. A command Sid owns that has no shortcut gives
/// `Some(None)`.
fn owned_command(command_id: i32) -> Option<Option<BrowserShortcut>> {
    owned()
        .iter()
        .find(|(id, _)| *id == command_id)
        .map(|(_, shortcut)| *shortcut)
}

pub(super) fn new(events: Events) -> CommandHandler {
    Commands::new(events)
}

wrap_command_handler! {
    struct Commands { events: Events }
    impl CommandHandler {
        fn on_chrome_command(
            &self,
            _browser: Option<&mut Browser>,
            command_id: i32,
            _disposition: WindowOpenDisposition,
        ) -> i32 {
            let Some(shortcut) = owned_command(command_id) else { return 0 };
            if let Some(shortcut) = shortcut {
                if matches!(shortcut, BrowserShortcut::Find) {
                    crate::diagnostics::line("find", "Chromium's Find command, taken by Sid");
                }
                self.events.send(EngineEvent::Shortcut(self.events.id(), shortcut));
            }
            1
        }

        // The rest keep what CEF does when nothing is said; the Rust defaults are all false.
        fn is_chrome_app_menu_item_visible(&self, _browser: Option<&mut Browser>, _command_id: i32) -> i32 { 1 }

        fn is_chrome_app_menu_item_enabled(&self, _browser: Option<&mut Browser>, _command_id: i32) -> i32 { 1 }

        fn is_chrome_page_action_icon_visible(&self, _icon_type: cef::ChromePageActionIconType) -> i32 { 1 }

        fn is_chrome_toolbar_button_visible(&self, _button_type: cef::ChromeToolbarButtonType) -> i32 { 1 }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_owned_command_is_named_once() {
        let mut names: Vec<_> = OWNED.iter().map(|(name, _)| *name).collect();
        names.sort_unstable();
        let before = names.len();
        names.dedup();
        assert_eq!(before, names.len());
        assert!(names.iter().all(|name| name.starts_with("IDC_")));
    }

    #[test]
    fn chromes_find_command_is_sids_find_bar() {
        // Chrome's own find bar does not exist in a page's window: its keys would go nowhere.
        assert!(OWNED.iter().any(|(name, shortcut)| {
            *name == "IDC_FIND" && matches!(shortcut, Some(BrowserShortcut::Find))
        }));
    }
}
