use crate::address_bar::*;
use browser_core::BrowserShortcut;
use gpui::{Action, App, KeyBinding, Menu, MenuItem, OsAction, actions};

use crate::{
    locale::t,
    sidebar::words::{CopyWords, SelectAllWords},
};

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
        SharePage,
        HardReload,
        PrintPage,
        ViewSource,
        ToggleDevTools,
        ShowConsole,
        InspectElements,
        BookmarkAllTabs,
        ToggleBookmarksBar,
        ShowTaskManager,
        ReportProblem,
        SelectTab1,
        SelectTab2,
        SelectTab3,
        SelectTab4,
        SelectTab5,
        SelectTab6,
        SelectTab7,
        SelectTab8,
        SelectLastTab,
        ShowTabOverview
    ]
);

// The File menu has it on every system, so the action does too.
actions!(browser, [NewTorWindow]);
#[cfg(not(target_os = "macos"))]
actions!(browser, [ToggleFullScreen]);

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
        // The words of the Agent panel's conversation, once a press has been on them.
        KeyBinding::new(&format!("{primary}-c"), CopyWords, Some("SidWords")),
        KeyBinding::new(&format!("{primary}-a"), SelectAllWords, Some("SidWords")),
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
        KeyBinding::new(&format!("{primary}-shift-r"), HardReload, None),
        KeyBinding::new(&format!("{primary}-p"), PrintPage, Some("Browser")),
        KeyBinding::new(&format!("{primary}-shift-d"), BookmarkAllTabs, None),
        KeyBinding::new(&format!("{primary}-shift-b"), ToggleBookmarksBar, None),
        KeyBinding::new("shift-escape", ShowTaskManager, Some("Browser")),
        KeyBinding::new(&format!("{primary}-1"), SelectTab1, None),
        KeyBinding::new(&format!("{primary}-2"), SelectTab2, None),
        KeyBinding::new(&format!("{primary}-3"), SelectTab3, None),
        KeyBinding::new(&format!("{primary}-4"), SelectTab4, None),
        KeyBinding::new(&format!("{primary}-5"), SelectTab5, None),
        KeyBinding::new(&format!("{primary}-6"), SelectTab6, None),
        KeyBinding::new(&format!("{primary}-7"), SelectTab7, None),
        KeyBinding::new(&format!("{primary}-8"), SelectTab8, None),
        KeyBinding::new(&format!("{primary}-9"), SelectLastTab, None),
        // Safari's key for its tab overview.
        KeyBinding::new(&format!("{primary}-shift-\\"), ShowTabOverview, None),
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
            // ⌘U underlines in editors: page source is ⌥⌘U, as in Safari and Chrome.
            KeyBinding::new("alt-cmd-u", ViewSource, Some("Browser")),
            // Developer Tools, as in Chrome: ⌥⌘I, the console ⌥⌘J, picking an element ⌥⌘C.
            KeyBinding::new("alt-cmd-i", ToggleDevTools, Some("Browser")),
            KeyBinding::new("alt-cmd-j", ShowConsole, Some("Browser")),
            KeyBinding::new("alt-cmd-c", InspectElements, Some("Browser")),
        ]);
    } else {
        cx.bind_keys([
            KeyBinding::new("ctrl-u", ViewSource, Some("Browser")),
            // Ctrl+Shift+J and C are Sid's own here (autofill, copy the address), so the
            // console and the picker are in the menu and in the tools themselves.
            KeyBinding::new("f12", ToggleDevTools, Some("Browser")),
            KeyBinding::new("ctrl-shift-i", ToggleDevTools, Some("Browser")),
            KeyBinding::new("f5", Refresh, None),
            KeyBinding::new("ctrl-f5", HardReload, None),
            KeyBinding::new("shift-f5", HardReload, None),
        ]);
    }
    // F11 (a Mac has the system's own way, in its menu).
    #[cfg(not(target_os = "macos"))]
    cx.bind_keys([KeyBinding::new("f11", ToggleFullScreen, None)]);
    cx.bind_keys(custom_bindings());
    // Bound last: in a field of many lines these keys come before the ones above.
    cx.bind_keys(crate::address_bar::multiline_key_bindings());
    cx.on_action(|_: &Quit, cx| {
        // ⌘Q held to quit (macOS): the hold is the question, so none is asked after it.
        if crate::app::hold_quit::take(holds_to_quit(cx), cx) {
            return;
        }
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
    // The Dock's menu of Sid's icon is made by `app::dock_menu`, with Chrome's lines.
    cx.on_action(|_: &NewTorWindow, cx| crate::app::tor::open_window(cx));
    cx.on_action(|_: &ReportProblem, cx| crate::app::report::save(cx));
    set_menus(cx);
}

/// Whether ⌘Q is held to quit: the choice of the profile of the window in front, else of any
/// browser window's.
fn holds_to_quit(cx: &mut App) -> bool {
    let windows: Vec<_> = cx
        .active_window()
        .into_iter()
        .chain(cx.windows())
        .filter_map(|handle| handle.downcast::<crate::window::BrowserWindow>())
        .collect();
    windows
        .into_iter()
        .find_map(|window| {
            window
                .update(cx, |view, _, _| !view.profile.preferences.quit_at_once)
                .ok()
        })
        .unwrap_or(true)
}

/// The menu bar. Set again when the person changes a shortcut, so that the keys shown beside the
/// commands are the keys that run them (`shortcuts::apply`).
pub(crate) fn set_menus(cx: &mut App) {
    let mut file_items = vec![
        MenuItem::action(t("New Tab"), NewTab),
        MenuItem::action(t("New Window"), NewWindow),
        MenuItem::action(t("New Incognito Window"), Incognito),
        MenuItem::action(t("New Tor Window"), NewTorWindow),
        MenuItem::action(t("Close Tab"), CloseTab),
        MenuItem::action(t("Close Window"), CloseWindow),
    ];
    file_items.push(MenuItem::action(t("Share Page…"), SharePage));
    file_items.push(MenuItem::action(t("Print…"), PrintPage));
    cx.set_menus(vec![
        Menu {
            name: t("Sid").into(),
            items: vec![
                MenuItem::action(t("Settings…"), OpenSettings),
                MenuItem::action(t("Quit Sid"), Quit),
            ],
        },
        Menu {
            name: t("File").into(),
            items: file_items,
        },
        edit_menu(),
        Menu {
            name: t("Navigate").into(),
            items: vec![
                MenuItem::action(t("Focus Address"), FocusAddress),
                MenuItem::action(t("Back"), Back),
                MenuItem::action(t("Forward"), Forward),
                MenuItem::action(t("Reload"), Refresh),
                MenuItem::action(t("Reload Ignoring Cache"), HardReload),
                MenuItem::action(t("Toggle Sid Panel"), ToggleSidebar),
                MenuItem::action(t("Toggle Tab Sidebar"), ToggleTabRail),
                MenuItem::action(t("Bookmark Page"), BookmarkPage),
                MenuItem::action(t("Bookmark All Tabs…"), BookmarkAllTabs),
                MenuItem::action(t("Copy Page Address"), CopyAddress),
                MenuItem::action(t("History"), OpenHistory),
            ],
        },
        Menu {
            name: t("View").into(),
            items: vec![
                MenuItem::action(t("Show or Hide Bookmarks Bar"), ToggleBookmarksBar),
                MenuItem::action(t("Zoom In"), ZoomIn),
                MenuItem::action(t("Zoom Out"), ZoomOut),
                MenuItem::action(t("Actual Size"), ResetZoom),
                MenuItem::separator(),
                MenuItem::action(t("Show All Tabs"), ShowTabOverview),
                MenuItem::separator(),
                MenuItem::action(t("View Page Source"), ViewSource),
                MenuItem::submenu(Menu {
                    name: t("Developer").into(),
                    items: vec![
                        MenuItem::action(t("Developer Tools"), ToggleDevTools),
                        MenuItem::action(t("JavaScript Console"), ShowConsole),
                        MenuItem::action(t("Inspect Elements"), InspectElements),
                        MenuItem::separator(),
                        MenuItem::action(t("View Page Source"), ViewSource),
                    ],
                }),
                MenuItem::action(t("Task Manager"), ShowTaskManager),
            ],
        },
        Menu {
            name: t("Help").into(),
            items: vec![MenuItem::action(t("Report a Problem…"), ReportProblem)],
        },
    ]);
}

/// The Edit menu: Cut, Copy, Paste and Select All.
///
/// On the Mac these four keys are not the page's own. Chromium takes ⌘X, ⌘C, ⌘V and ⌘A from the
/// menu bar, as `cut:`, `copy:`, `paste:` and `selectAll:` sent to whatever has the keyboard, and
/// a page of Chrome style is a window of Chromium's own over Sid's. A menu bar with no such items
/// (Sid had none before) leaves the four keys with nothing to send to a page, a form of Settings
/// or the tools. The fields Sid draws itself (the address bar, the panel's field) bind the keys
/// in the keymap above and do not need the menu.
/// These items send the Mac's own messages, which the page answers when it has the keyboard, and
/// which GPUI turns into the field's actions (`address_bar::Copy` and the rest) when a field of
/// Sid's has it. The keys shown beside them are those of the keymap. The page's keyboard handler
/// (`engine-cef`, `client/keyboard.rs`) also runs the four on the page's focused frame when a key
/// of them comes back from Chromium unhandled, so that they do not depend on the menu alone.
fn edit_menu() -> Menu {
    Menu {
        name: crate::locale::t_in("menu", "Edit").into(),
        items: vec![
            MenuItem::os_action(t("Cut"), Cut, OsAction::Cut),
            MenuItem::os_action(t("Copy"), Copy, OsAction::Copy),
            MenuItem::os_action(t("Paste"), Paste, OsAction::Paste),
            MenuItem::os_action(t("Select All"), SelectAll, OsAction::SelectAll),
        ],
    }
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
        BrowserShortcut::HardReload => Box::new(HardReload),
        BrowserShortcut::Print => Box::new(PrintPage),
        BrowserShortcut::ViewSource => Box::new(ViewSource),
        BrowserShortcut::BookmarkAllTabs => Box::new(BookmarkAllTabs),
        BrowserShortcut::BookmarksBar => Box::new(ToggleBookmarksBar),
        BrowserShortcut::TaskManager => Box::new(ShowTaskManager),
        BrowserShortcut::DevTools => Box::new(ToggleDevTools),
        BrowserShortcut::DevToolsConsole => Box::new(ShowConsole),
        BrowserShortcut::InspectElements => Box::new(InspectElements),
        #[cfg(not(target_os = "macos"))]
        BrowserShortcut::FullScreen => Box::new(ToggleFullScreen),
        #[cfg(not(target_os = "macos"))]
        BrowserShortcut::TabOverview => Box::new(ShowTabOverview),
        BrowserShortcut::SelectTab(place) => match place {
            1 => Box::new(SelectTab1),
            2 => Box::new(SelectTab2),
            3 => Box::new(SelectTab3),
            4 => Box::new(SelectTab4),
            5 => Box::new(SelectTab5),
            6 => Box::new(SelectTab6),
            7 => Box::new(SelectTab7),
            8 => Box::new(SelectTab8),
            _ => Box::new(SelectLastTab),
        },
    }
}

/// The person's own keys for commands: the default keys of a changed command do nothing, in
/// the context they were bound in, and the new ones run it there.
fn custom_bindings() -> Vec<KeyBinding> {
    let keys = crate::shortcuts::current();
    let mac = cfg!(target_os = "macos");
    let mut bindings = Vec::new();
    for command in &browser_core::REMAPPABLE {
        let Some(chosen) = keys.get(command.name) else {
            continue;
        };
        let context = command.context.map(|context| {
            std::rc::Rc::new(
                gpui::KeyBindingContextPredicate::parse(context)
                    .expect("keymap contexts are written to parse"),
            )
        });
        let bind = |keys: &str, action: Box<dyn Action>| {
            KeyBinding::load(
                keys,
                action,
                context.clone(),
                false,
                None,
                &gpui::DummyKeyboardMapper,
            )
            .ok()
        };
        bindings.extend(bind(&command.default_keys(mac), Box::new(gpui::NoAction)));
        bindings.extend(bind(chosen, action_for(command.shortcut)));
    }
    bindings
}

#[cfg(test)]
mod tests {
    use super::*;

    /// `OsAction` is not `Debug`, so a test says which it is in words.
    fn os_action_name(action: Option<OsAction>) -> &'static str {
        match action {
            Some(OsAction::Cut) => "cut",
            Some(OsAction::Copy) => "copy",
            Some(OsAction::Paste) => "paste",
            Some(OsAction::SelectAll) => "select all",
            Some(OsAction::Undo) => "undo",
            Some(OsAction::Redo) => "redo",
            None => "none",
        }
    }

    #[test]
    fn the_edit_menu_sends_the_systems_four_editing_messages() {
        let menu = edit_menu();
        assert_eq!(menu.name.as_ref(), "Edit");
        let items: Vec<_> = menu
            .items
            .iter()
            .map(|item| match item {
                MenuItem::Action {
                    name,
                    action,
                    os_action,
                } => (name.to_string(), action.name(), os_action_name(*os_action)),
                _ => panic!("the Edit menu is four items and nothing else"),
            })
            .collect();
        assert_eq!(
            items,
            [
                ("Cut".to_owned(), "address::Cut", "cut"),
                ("Copy".to_owned(), "address::Copy", "copy"),
                ("Paste".to_owned(), "address::Paste", "paste"),
                ("Select All".to_owned(), "address::SelectAll", "select all"),
            ]
        );
    }

    #[test]
    fn the_edit_menu_is_told_in_korean_as_koreans_browsers_tell_it() {
        let ((menu, _), missing) = crate::locale::testing::drawn_in(true, || (edit_menu(), ()));
        assert_eq!(menu.name.as_ref(), "편집");
        let names: Vec<_> = menu
            .items
            .iter()
            .filter_map(|item| match item {
                MenuItem::Action { name, .. } => Some(name.to_string()),
                _ => None,
            })
            .collect();
        assert_eq!(names, ["잘라내기", "복사", "붙여넣기", "모두 선택"]);
        assert!(
            missing.is_empty(),
            "no word of it lacks Korean: {missing:?}"
        );
    }
}
