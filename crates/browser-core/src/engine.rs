use crate::TabId;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Navigation {
    pub loading: bool,
    pub can_go_back: bool,
    pub can_go_forward: bool,
}

#[derive(Clone, Debug)]
pub enum NavigationCommand {
    Load(String),
    Back,
    Forward,
    Reload,
    Stop,
    Edit(EditCommand),
    Print,
}

#[derive(Clone, Copy, Debug)]
pub enum EditCommand {
    Cut,
    Copy,
    Paste,
    SelectAll,
}

#[derive(Debug, Default)]
pub struct PageMenu {
    pub x: i32,
    pub y: i32,
    pub link: Option<String>,
    pub has_selection: bool,
    pub editable: bool,
}

#[derive(Clone, Copy, Debug)]
pub enum BrowserShortcut {
    Address,
    NewTab,
    CloseTab,
    ReopenTab,
    SearchTabs,
    NextTab,
    PreviousTab,
    Back,
    Forward,
    Reload,
    Bookmark,
    CopyAddress,
    History,
    Settings,
    AgentPanel,
    TabSidebar,
    Stop,
}

#[derive(Debug)]
pub enum EngineEvent {
    Address(TabId, String),
    Title(TabId, String),
    Navigation(TabId, Navigation),
    OpenTab(TabId, String),
    Closed(TabId),
    Shortcut(TabId, BrowserShortcut),
    PageMenu(TabId, PageMenu),
}
