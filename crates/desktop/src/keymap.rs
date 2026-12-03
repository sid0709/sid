use crate::address_bar::*;
use browser_core::BrowserShortcut;
use gpui::{Action, App, KeyBinding, Menu, MenuItem, actions};

actions!(
    browser,
    [
        Back,
        Forward,
        Refresh,
        FocusAddress,
        NewTab,
        CloseTab,
        ReopenTab,
        SearchTabs,
        NextTab,
        PreviousTab,
        ToggleSidebar,
        ToggleTabRail,
        BookmarkPage,
        CopyAddress,
        OpenHistory,
        OpenSettings,
        Dismiss,
        Quit
    ]
);

pub(crate) fn install(cx: &mut App) {
    let primary = if cfg!(target_os = "macos") {
        "cmd"
    } else {
        "ctrl"
    };
    let address = Some("AddressBar");
    cx.bind_keys([
        KeyBinding::new("backspace", Backspace, address),
        KeyBinding::new("delete", Delete, address),
        KeyBinding::new("left", Left, address),
        KeyBinding::new("right", Right, address),
        KeyBinding::new("shift-left", SelectLeft, address),
        KeyBinding::new("shift-right", SelectRight, address),
        KeyBinding::new("home", Home, address),
        KeyBinding::new("end", End, address),
        KeyBinding::new(&format!("{primary}-a"), SelectAll, address),
        KeyBinding::new(&format!("{primary}-c"), Copy, address),
        KeyBinding::new(&format!("{primary}-x"), Cut, address),
        KeyBinding::new(&format!("{primary}-v"), Paste, address),
        KeyBinding::new("enter", Submit, address),
        KeyBinding::new("escape", Dismiss, None),
        KeyBinding::new("escape", CancelEdit, address),
        KeyBinding::new("alt-left", Back, None),
        KeyBinding::new("alt-right", Forward, None),
        KeyBinding::new(&format!("{primary}-r"), Refresh, None),
        KeyBinding::new(&format!("{primary}-l"), FocusAddress, None),
        KeyBinding::new(&format!("{primary}-t"), NewTab, None),
        KeyBinding::new(&format!("{primary}-w"), CloseTab, None),
        KeyBinding::new(&format!("{primary}-shift-t"), ReopenTab, None),
        KeyBinding::new(&format!("{primary}-shift-a"), SearchTabs, None),
        KeyBinding::new("ctrl-tab", NextTab, None),
        KeyBinding::new("ctrl-shift-tab", PreviousTab, None),
        KeyBinding::new(&format!("{primary}-q"), Quit, None),
        KeyBinding::new(&format!("{primary}-k"), ToggleSidebar, None),
        KeyBinding::new(&format!("{primary}-d"), BookmarkPage, None),
        KeyBinding::new(&format!("{primary}-shift-c"), CopyAddress, None),
        KeyBinding::new(&format!("{primary}-y"), OpenHistory, None),
        KeyBinding::new(&format!("{primary}-,"), OpenSettings, None),
        KeyBinding::new(
            if cfg!(target_os = "macos") {
                "ctrl-cmd-s"
            } else {
                "ctrl-shift-s"
            },
            ToggleTabRail,
            None,
        ),
    ]);
    if cfg!(target_os = "macos") {
        cx.bind_keys([
            KeyBinding::new("ctrl-cmd-space", ShowCharacterPalette, address),
            KeyBinding::new("cmd-[", Back, None),
            KeyBinding::new("cmd-]", Forward, None),
        ]);
    }
    cx.on_action(|_: &Quit, cx| cx.quit());
    cx.set_menus(vec![
        Menu {
            name: "Sid".into(),
            items: vec![
                MenuItem::action("Settings…", OpenSettings),
                MenuItem::action("Quit Sid", Quit),
            ],
        },
        Menu {
            name: "File".into(),
            items: vec![
                MenuItem::action("New Tab", NewTab),
                MenuItem::action("Close Tab", CloseTab),
            ],
        },
        Menu {
            name: "Navigate".into(),
            items: vec![
                MenuItem::action("Focus Address", FocusAddress),
                MenuItem::action("Back", Back),
                MenuItem::action("Forward", Forward),
                MenuItem::action("Reload", Refresh),
                MenuItem::action("Toggle Sid Panel", ToggleSidebar),
                MenuItem::action("Toggle Tab Sidebar", ToggleTabRail),
                MenuItem::action("Bookmark Page", BookmarkPage),
                MenuItem::action("Copy Page Address", CopyAddress),
                MenuItem::action("History", OpenHistory),
            ],
        },
    ]);
}

pub(crate) fn action_for(shortcut: BrowserShortcut) -> Box<dyn Action> {
    match shortcut {
        BrowserShortcut::Address => Box::new(FocusAddress),
        BrowserShortcut::NewTab => Box::new(NewTab),
        BrowserShortcut::CloseTab => Box::new(CloseTab),
        BrowserShortcut::ReopenTab => Box::new(ReopenTab),
        BrowserShortcut::SearchTabs => Box::new(SearchTabs),
        BrowserShortcut::NextTab => Box::new(NextTab),
        BrowserShortcut::PreviousTab => Box::new(PreviousTab),
        BrowserShortcut::Back => Box::new(Back),
        BrowserShortcut::Forward => Box::new(Forward),
        BrowserShortcut::Reload => Box::new(Refresh),
        BrowserShortcut::Bookmark => Box::new(BookmarkPage),
        BrowserShortcut::CopyAddress => Box::new(CopyAddress),
        BrowserShortcut::History => Box::new(OpenHistory),
        BrowserShortcut::Settings => Box::new(OpenSettings),
        BrowserShortcut::AgentPanel => Box::new(ToggleSidebar),
        BrowserShortcut::TabSidebar => Box::new(ToggleTabRail),
        BrowserShortcut::Stop => Box::new(Dismiss),
    }
}
