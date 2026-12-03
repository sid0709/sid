use crate::TabId;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Navigation {
    pub loading: bool,
    pub can_go_back: bool,
    pub can_go_forward: bool,
}

#[derive(Debug)]
pub enum NavigationCommand {
    Load(String),
    Back,
    Forward,
    Reload,
    Stop,
}

#[derive(Clone, Copy, Debug)]
pub enum BrowserShortcut {
    Address,
    NewTab,
    CloseTab,
    NextTab,
    PreviousTab,
    Back,
    Forward,
    Reload,
    Bookmark,
    CopyAddress,
    History,
    AgentPanel,
    TabSidebar,
    Stop,
}

#[derive(Debug)]
pub enum EngineEvent {
    Address(TabId, String),
    Title(TabId, String),
    Navigation(TabId, Navigation),
    OpenTab(String),
    Closed(TabId),
    Shortcut(TabId, BrowserShortcut),
}
