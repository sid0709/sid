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
        NewWindow,
        Incognito,
        FindPage,
        ZoomIn,
        ZoomOut,
        ResetZoom,
        CloseTab,
        CloseWindow,
        ReopenTab,
        SearchTabs,
        NextTab,
        PreviousTab,
        ToggleSidebar,
        FillPage,
        LassoPage,
        AskSelection,
        ToggleCaretBrowsing,
        ToggleTabRail,
        BookmarkPage,
        CopyAddress,
        OpenHistory,
        OpenSettings,
        Dismiss,
        Quit,
        SharePage
    ]
);

#[cfg(target_os = "macos")]
actions!(browser, [DockNewWindow, DockNewPrivateWindow]);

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
        KeyBinding::new("tab", SiteSearchShortcut, address),
        KeyBinding::new("down", NextSuggestion, address),
        KeyBinding::new("up", PreviousSuggestion, address),
        KeyBinding::new("escape", Dismiss, None),
        KeyBinding::new("escape", CancelEdit, address),
        KeyBinding::new("f7", ToggleCaretBrowsing, Some("Browser")),
        KeyBinding::new("alt-left", Back, None),
        KeyBinding::new("alt-right", Forward, None),
        KeyBinding::new(&format!("{primary}-r"), Refresh, None),
        KeyBinding::new(&format!("{primary}-l"), FocusAddress, None),
        KeyBinding::new(&format!("{primary}-shift-j"), FillPage, Some("Browser")),
        KeyBinding::new(&format!("{primary}-shift-l"), LassoPage, Some("Browser")),
        KeyBinding::new(&format!("{primary}-shift-e"), AskSelection, Some("Browser")),
        KeyBinding::new(&format!("{primary}-t"), NewTab, None),
        KeyBinding::new(&format!("{primary}-n"), NewWindow, Some("Browser")),
        KeyBinding::new(&format!("{primary}-shift-n"), Incognito, None),
        KeyBinding::new(&format!("{primary}-f"), FindPage, Some("Browser")),
        KeyBinding::new(&format!("{primary}-="), ZoomIn, Some("Browser")),
        KeyBinding::new(&format!("{primary}-shift-="), ZoomIn, Some("Browser")),
        KeyBinding::new(&format!("{primary}--"), ZoomOut, Some("Browser")),
        KeyBinding::new(&format!("{primary}-0"), ResetZoom, Some("Browser")),
        KeyBinding::new(&format!("{primary}-w"), CloseTab, None),
        KeyBinding::new(&format!("{primary}-shift-w"), CloseWindow, None),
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
    // Bound last: in a field of many lines these keys come before the ones above.
    cx.bind_keys(crate::address_bar::multiline_key_bindings());
    cx.on_action(|_: &Quit, cx| {
        let browser = cx
            .active_window()
            .and_then(|handle| handle.downcast::<crate::window::BrowserWindow>());
        if let Some(browser) = browser
            && browser
                .update(cx, |view, window, cx| view.request_quit(window, cx))
                .is_ok()
        {
            return;
        }
        crate::app::request_quit(cx);
    });
    let mut file_items = vec![
        MenuItem::action("New Tab", NewTab),
        MenuItem::action("New Window", NewWindow),
        MenuItem::action("New Incognito Window", Incognito),
        MenuItem::action("Close Tab", CloseTab),
        MenuItem::action("Close Window", CloseWindow),
    ];
    #[cfg(target_os = "macos")]
    file_items.push(MenuItem::action("Share Page…", SharePage));
    #[cfg(target_os = "macos")]
    {
        cx.on_action(|_: &DockNewWindow, cx| crate::app::open_dock_window(false, cx));
        cx.on_action(|_: &DockNewPrivateWindow, cx| crate::app::open_dock_window(true, cx));
        let mut dock = vec![MenuItem::action("New Window", DockNewWindow)];
        if cx
            .global::<crate::app::RuntimeSettings>()
            .policy()
            .policy
            .allows_incognito()
        {
            dock.push(MenuItem::action("New Private Window", DockNewPrivateWindow));
        }
        cx.set_dock_menu(dock);
    }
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
            items: file_items,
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
        BrowserShortcut::NewWindow => Box::new(NewWindow),
        BrowserShortcut::Incognito => Box::new(Incognito),
        BrowserShortcut::Find => Box::new(FindPage),
        BrowserShortcut::ZoomIn => Box::new(ZoomIn),
        BrowserShortcut::ZoomOut => Box::new(ZoomOut),
        BrowserShortcut::ResetZoom => Box::new(ResetZoom),
        BrowserShortcut::CloseTab => Box::new(CloseTab),
        BrowserShortcut::CloseWindow => Box::new(CloseWindow),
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
        BrowserShortcut::Autofill => Box::new(FillPage),
        BrowserShortcut::Lasso => Box::new(LassoPage),
        BrowserShortcut::SelectText => Box::new(AskSelection),
        BrowserShortcut::CaretBrowsing => Box::new(ToggleCaretBrowsing),
        BrowserShortcut::TabSidebar => Box::new(ToggleTabRail),
        BrowserShortcut::Stop => Box::new(Dismiss),
    }
}
