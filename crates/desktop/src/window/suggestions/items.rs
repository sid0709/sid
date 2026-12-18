//! What the command bar lists and how a row of it reads: the groups the canvas names (`Go`,
//! `Tabs in …`, `Actions`), each row's icon, its title, the words after it and the hint at its
//! end, and the things the bar can do that no typed text says (the canvas's `actions`).

use browser_core::Tab;

use super::*;
use crate::{
    chrome::popup::look::keys,
    locale::{phrase, t},
};

/// The parts of the list, in the order they are told: each under its own name.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub(crate) enum Group {
    /// Where the typed text goes.
    Go,
    Answer,
    /// The tabs of the workspace, when nothing is typed.
    TabsHere,
    Tabs,
    Bookmarks,
    History,
    /// What the search engine suggests.
    Suggestions,
    Actions,
}

impl Group {
    pub(crate) fn label(self, browser: &BrowserWindow) -> String {
        match self {
            Self::Go => t("Go").to_owned(),
            Self::Answer => t("Answer").to_owned(),
            Self::TabsHere => phrase("Tabs in {}", &[&browser.workspace_name()]),
            Self::Tabs => t("Tabs").to_owned(),
            Self::Bookmarks => t("Bookmarks").to_owned(),
            Self::History => t("History").to_owned(),
            Self::Suggestions => t("Search suggestions").to_owned(),
            Self::Actions => t("Actions").to_owned(),
        }
    }
}

/// Something the bar does that no text says. Each is listed when nothing is typed, and by its
/// title when something is.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Action {
    NewTab,
    Agent,
    FullAgent,
    /// Tabs across the top, or down the side.
    Layout,
    Workspace(usize),
    NewWorkspace,
    Reopen,
}

/// What stands on a row's tile.
#[derive(Clone, Debug, PartialEq)]
pub(crate) enum Tile {
    /// An icon, by name and size.
    Glyph(&'static str, f32),
    /// A tab's own icon, which its site gave it.
    Site(TabId),
    /// A workspace, as the sidebar marks it, in its ink.
    Space(usize),
}

/// A row as it is drawn.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Row {
    pub(crate) tile: Tile,
    pub(crate) title: String,
    /// What follows the title, quieter: the site of a page.
    pub(crate) sub: String,
    /// What is at the row's end, quieter still: what pressing it does, or its keys.
    pub(crate) hint: String,
}

/// How many other tabs of the workspace the bar lists before anything is typed.
const IDLE_TABS: usize = 5;

impl Action {
    /// Every action that can be done now, in the order the canvas lists them.
    pub(super) fn available(browser: &BrowserWindow) -> Vec<Self> {
        let mut actions = vec![Self::NewTab];
        if browser.uses_ai() {
            actions.extend([Self::Agent, Self::FullAgent]);
        }
        actions.push(Self::Layout);
        if browser.tabs.can_reopen() && !browser.kind.is_private() {
            actions.push(Self::Reopen);
        }
        let here = browser.tabs.workspace();
        actions.extend(
            (0..browser.workspace_names().count())
                .filter(|&index| index != here)
                .map(Self::Workspace),
        );
        actions.push(Self::NewWorkspace);
        actions
    }

    pub(crate) fn title(self, browser: &BrowserWindow) -> String {
        match self {
            Self::NewTab => t("New tab").to_owned(),
            Self::Agent if browser.sidebar.open => t("Hide the agent").to_owned(),
            Self::Agent => t("Open the agent").to_owned(),
            Self::FullAgent => t("Full Agent mode").to_owned(),
            Self::Layout if browser.profile.horizontal_tabs => {
                t("Switch to vertical tabs").to_owned()
            }
            Self::Layout => t("Switch to horizontal tabs").to_owned(),
            Self::Workspace(index) => phrase(
                "Go to {}",
                &[&browser.workspace_names().nth(index).unwrap_or_default()],
            ),
            Self::NewWorkspace => t("New workspace").to_owned(),
            Self::Reopen => t("Reopen Closed Tab").to_owned(),
        }
    }

    fn hint(self) -> String {
        match self {
            Self::NewTab => keys("⌘T", "Ctrl+T").to_owned(),
            Self::Agent | Self::FullAgent => t("Agent").to_owned(),
            Self::Layout => t("Layout").to_owned(),
            Self::Workspace(_) => t("Workspace").to_owned(),
            Self::NewWorkspace => String::new(),
            Self::Reopen => keys("⇧⌘T", "Ctrl+Shift+T").to_owned(),
        }
    }

    fn tile(self, browser: &BrowserWindow) -> Tile {
        match self {
            Self::NewTab | Self::NewWorkspace => Tile::Glyph("plus", 16.),
            Self::Agent | Self::FullAgent => Tile::Glyph("menu-agent", 14.),
            Self::Layout if browser.profile.horizontal_tabs => Tile::Glyph("menu-vertical", 16.),
            Self::Layout => Tile::Glyph("menu-horizontal", 16.),
            Self::Workspace(index) => Tile::Space(index),
            Self::Reopen => Tile::Glyph("menu-archive", 16.),
        }
    }

    pub(crate) fn run(
        self,
        browser: &mut BrowserWindow,
        window: &mut Window,
        cx: &mut Context<BrowserWindow>,
    ) {
        match self {
            Self::NewTab => browser.new_tab(window, cx),
            Self::Agent => browser.toggle_agent(window, cx),
            Self::FullAgent => browser.show_full_agent(window, cx),
            Self::Layout => browser.toggle_tab_layout(window, cx),
            Self::Workspace(index) => browser.switch_workspace(index, window, cx),
            Self::NewWorkspace => browser.begin_input(Popup::AddWorkspace, "", window, cx),
            Self::Reopen => browser.reopen_tab(window, cx),
        }
    }
}

/// Where the text typed in the bar goes.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) enum Target {
    /// A page: the site's name.
    Open(String),
    /// A search of the engine the profile uses.
    Search,
}

/// The site an address is on: its host without `www.`, or the address itself where it has none.
pub(crate) fn site_of(address: &str) -> String {
    url::Url::parse(address)
        .ok()
        .and_then(|url| {
            url.host_str()
                .map(|host| host.trim_start_matches("www.").to_owned())
        })
        .unwrap_or_else(|| address.to_owned())
}

impl Suggestion {
    /// A tab, as the bar offers it.
    pub(super) fn tab(tab: &Tab) -> Self {
        Self::Tab {
            id: tab.id,
            title: tab.title.clone(),
            address: tab.address.clone(),
            workspace: tab.workspace,
        }
    }

    /// The part of the list this row is in. With nothing typed the tabs are the workspace's.
    pub(crate) fn group(&self, idle: bool) -> Group {
        match self {
            Self::Go { .. } | Self::Ask(_) => Group::Go,
            Self::Answer { .. } => Group::Answer,
            Self::Tab { .. } if idle => Group::TabsHere,
            Self::Tab { .. } => Group::Tabs,
            Self::Bookmark(_) => Group::Bookmarks,
            Self::History(_) => Group::History,
            Self::Search(_) => Group::Suggestions,
            Self::Command(_) | Self::Do(_) => Group::Actions,
        }
    }

    /// How the row reads.
    pub(crate) fn row(&self, browser: &BrowserWindow) -> Row {
        let row = |tile, title: String, sub: String, hint: String| Row {
            tile,
            title,
            sub,
            hint,
        };
        match self {
            Self::Go { text, new_tab } => {
                // With the bar open to make a new tab every way of going there makes one.
                let apart = *new_tab || browser.address_new_tab;
                let hint = if apart { t("New tab") } else { t("This tab") };
                match browser.go_target(text) {
                    Target::Open(site) if *new_tab => row(
                        Tile::Glyph("plus", 16.),
                        phrase("Open {} in a new tab", &[&site]),
                        String::new(),
                        hint.to_owned(),
                    ),
                    Target::Open(site) => row(
                        Tile::Glyph("arrow-up-right-bold", 16.),
                        phrase("Open {}", &[&site]),
                        String::new(),
                        hint.to_owned(),
                    ),
                    Target::Search if *new_tab => row(
                        Tile::Glyph("plus", 16.),
                        t("Search in a new tab").to_owned(),
                        String::new(),
                        hint.to_owned(),
                    ),
                    Target::Search => row(
                        Tile::Glyph("search", 16.),
                        phrase(
                            "Search {} for “{}”",
                            &[&browser.profile.search_engine.name(), text],
                        ),
                        String::new(),
                        hint.to_owned(),
                    ),
                }
            }
            Self::Ask(text) => row(
                Tile::Glyph("menu-agent", 14.),
                phrase("Ask the agent: “{}”", &[text]),
                String::new(),
                t("Agent").to_owned(),
            ),
            Self::Answer { question, answer } => row(
                Tile::Glyph("sliders", 16.),
                format!("{question} = {answer}"),
                String::new(),
                t("Copy").to_owned(),
            ),
            Self::Tab {
                id,
                title,
                address,
                workspace,
            } => {
                let here = browser.tabs.visible().any(|tab| tab.id == *id);
                row(
                    Tile::Site(*id),
                    if title.is_empty() {
                        address.clone()
                    } else {
                        title.clone()
                    },
                    site_of(address),
                    if here {
                        t("Switch to tab").to_owned()
                    } else {
                        browser
                            .workspace_names()
                            .nth(*workspace)
                            .unwrap_or_default()
                            .to_owned()
                    },
                )
            }
            Self::Bookmark(link) | Self::History(link) => {
                let bookmark = matches!(self, Self::Bookmark(_));
                row(
                    Tile::Glyph(if bookmark { "bookmark" } else { "history" }, 16.),
                    if link.title.is_empty() {
                        link.url.clone()
                    } else {
                        link.title.clone()
                    },
                    site_of(&link.url),
                    if bookmark {
                        t("Bookmark").to_owned()
                    } else {
                        t("History").to_owned()
                    },
                )
            }
            Self::Search(text) => row(
                Tile::Glyph("search", 16.),
                text.clone(),
                String::new(),
                String::new(),
            ),
            Self::Command(index) => row(
                Tile::Glyph("bolt", 16.),
                t(address_actions::COMMANDS[*index].label).to_owned(),
                String::new(),
                String::new(),
            ),
            Self::Do(action) => row(
                action.tile(browser),
                action.title(browser),
                String::new(),
                action.hint(),
            ),
        }
    }
}

impl BrowserWindow {
    /// The name of the workspace the window is in.
    pub(crate) fn workspace_name(&self) -> String {
        self.workspace_names()
            .nth(self.tabs.workspace())
            .unwrap_or_default()
            .to_owned()
    }

    /// Where `text` goes, as pressing Return on it would take it.
    pub(super) fn go_target(&self, text: &str) -> Target {
        let address = self.address_for(text);
        if address == search_address(self.profile.search_engine.endpoint(), text) {
            Target::Search
        } else {
            Target::Open(site_of(&address))
        }
    }

    /// The list of an address nobody has changed: the other tabs of the workspace, and what can
    /// be done.
    pub(super) fn idle_suggestions(&self) -> Vec<Suggestion> {
        let active = self.tabs.active().map(|tab| tab.id);
        let tabs = self
            .tabs
            .visible()
            .filter(|tab| Some(tab.id) != active && tab.address != NEW_TAB)
            .take(IDLE_TABS)
            .map(Suggestion::tab);
        tabs.chain(Action::available(self).into_iter().map(Suggestion::Do))
            .collect()
    }

    /// What the actions that no command of the address already names offer for typed `text`.
    pub(super) fn matching_actions(&self, text: &str) -> Vec<Suggestion> {
        let needle = text.to_lowercase();
        Action::available(self)
            .into_iter()
            .filter(|action| !matches!(action, Action::NewTab | Action::Agent))
            .filter(|action| action.title(self).to_lowercase().contains(&needle))
            .map(Suggestion::Do)
            .collect()
    }

    /// The first rows of the list for typed `text`: where it goes, and the agent.
    pub(super) fn go_suggestions(&self, text: &str) -> Vec<Suggestion> {
        let mut out = vec![Suggestion::Go {
            text: text.to_owned(),
            new_tab: false,
        }];
        // With the bar open to make a new tab the first row already does.
        if !self.address_new_tab {
            out.push(Suggestion::Go {
                text: text.to_owned(),
                new_tab: true,
            });
        }
        out.extend(self.ask_suggestion());
        out
    }
}

/// The place in the list's children of the row at `index`, which the group names stand among.
pub(crate) fn child_index(values: &[Suggestion], idle: bool, index: usize) -> usize {
    let mut names = 0;
    let mut last = None;
    for value in values.iter().take(index + 1) {
        let group = value.group(idle);
        if last != Some(group) {
            names += 1;
            last = Some(group);
        }
    }
    index + names
}

#[cfg(test)]
mod tests {
    use super::*;

    fn link(title: &str, url: &str) -> Link {
        Link::new(title.to_owned(), url.to_owned())
    }

    #[test]
    fn a_site_is_named_without_its_www() {
        assert_eq!(site_of("https://www.example.com/a/b?c=d"), "example.com");
        assert_eq!(site_of("https://docs.example.com/"), "docs.example.com");
        assert_eq!(site_of("not an address"), "not an address");
    }

    #[test]
    fn the_groups_are_told_in_the_order_of_the_canvas() {
        let mut groups = [
            Group::Actions,
            Group::Suggestions,
            Group::History,
            Group::Bookmarks,
            Group::Tabs,
            Group::TabsHere,
            Group::Answer,
            Group::Go,
        ];
        groups.sort();
        assert_eq!(
            groups,
            [
                Group::Go,
                Group::Answer,
                Group::TabsHere,
                Group::Tabs,
                Group::Bookmarks,
                Group::History,
                Group::Suggestions,
                Group::Actions,
            ]
        );
    }

    #[test]
    fn a_row_belongs_to_the_group_of_its_kind_and_the_tabs_are_the_workspaces_when_idle() {
        let id = browser_core::Tabs::default().open(String::from("https://a.example/"));
        let tab = Suggestion::Tab {
            id,
            title: String::new(),
            address: String::new(),
            workspace: 0,
        };
        assert_eq!(tab.group(true), Group::TabsHere);
        assert_eq!(tab.group(false), Group::Tabs);
        assert_eq!(Suggestion::Ask(String::new()).group(false), Group::Go);
        assert_eq!(Suggestion::Do(Action::Layout).group(true), Group::Actions);
        assert_eq!(Suggestion::Command(0).group(false), Group::Actions);
        assert_eq!(
            Suggestion::Bookmark(link("a", "https://a.example/")).group(false),
            Group::Bookmarks
        );
    }

    #[test]
    fn the_place_of_a_row_among_the_children_counts_the_names_before_it() {
        let go = || Suggestion::Go {
            text: String::new(),
            new_tab: false,
        };
        let values = [
            go(),
            go(),
            Suggestion::Bookmark(link("a", "https://a.example/")),
            Suggestion::Command(0),
        ];
        // Go name, row, row, Bookmarks name, row, Actions name, row.
        assert_eq!(child_index(&values, false, 0), 1);
        assert_eq!(child_index(&values, false, 1), 2);
        assert_eq!(child_index(&values, false, 2), 4);
        assert_eq!(child_index(&values, false, 3), 6);
    }
}
