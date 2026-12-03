use crate::address_bar::*;
use gpui::{App, KeyBinding, Menu, MenuItem, actions};

actions!(
    browser,
    [
        Back,
        Forward,
        Refresh,
        FocusAddress,
        NewTab,
        CloseTab,
        NextTab,
        PreviousTab,
        ToggleSidebar,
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
        KeyBinding::new("escape", CancelEdit, address),
        KeyBinding::new("alt-left", Back, None),
        KeyBinding::new("alt-right", Forward, None),
        KeyBinding::new(&format!("{primary}-r"), Refresh, None),
        KeyBinding::new(&format!("{primary}-l"), FocusAddress, None),
        KeyBinding::new(&format!("{primary}-t"), NewTab, None),
        KeyBinding::new(&format!("{primary}-w"), CloseTab, None),
        KeyBinding::new("ctrl-tab", NextTab, None),
        KeyBinding::new("ctrl-shift-tab", PreviousTab, None),
        KeyBinding::new(&format!("{primary}-q"), Quit, None),
        KeyBinding::new(&format!("{primary}-k"), ToggleSidebar, None),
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
            name: "SID".into(),
            items: vec![MenuItem::action("Quit SID", Quit)],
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
            ],
        },
    ]);
}
