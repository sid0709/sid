//! What the command bar lists: the dialog the address opens (`chrome/popup/palette.rs`). With the
//! page's own address in its field it lists the tabs of the workspace and what can be done; once
//! something is typed it lists where that goes and what matches it: the tabs, the bookmarks, the
//! pages visited, what the search engine suggests and the commands.

use std::{collections::HashSet, time::Duration};

use browser_core::{
    Bookmark, Link, NEW_TAB, SearchEngine, TabId, instant_answer, resolve_address_with_search,
    search_address,
};
use gpui::{AppContext as _, ClipboardItem, Context, Focusable as _, Task, Timer, Window};

use super::{BrowserWindow, address_actions, visible_address};
use crate::chrome::popup::Popup;

mod items;
mod local;
mod open;
mod request;

pub(crate) use items::{Action, Group, Row, Tile};

/// How many matches of each kind a plain query lists.
const LIMIT: usize = 3;

const HISTORY_LIMIT: usize = 4;

/// How many matches a scope such as `@history` lists.
const SCOPE_LIMIT: usize = 10;

#[derive(Default)]
pub(super) struct Suggestions {
    query: String,
    task: Option<Task<()>>,
    /// What the browser itself knows: an answer, commands, tabs, bookmarks and history.
    local: Vec<Suggestion>,
    /// What the search engine suggests.
    web: Vec<Suggestion>,
    values: Vec<Suggestion>,
    pub(super) selected: Option<usize>,
    /// The list is the one of an address nobody has changed: the tabs and the actions.
    idle: bool,
    /// The person moved the highlight, with the keys or the pointer, since the list was made.
    moved: bool,
}

#[derive(Clone)]
pub(crate) enum Suggestion {
    Search(String),
    Bookmark(Link),
    History(Link),
    Tab {
        id: TabId,
        title: String,
        address: String,
        workspace: usize,
    },
    Answer {
        question: String,
        answer: String,
    },
    Command(usize),
    Ask(String),
    /// Where what was typed goes: opened if it is an address, searched for if it is not, in this
    /// tab or in a new one.
    Go {
        text: String,
        new_tab: bool,
    },
    /// Something to do that no text says.
    Do(Action),
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Scope {
    Tabs,
    Bookmarks,
    History,
}

/// The scope that a `@tabs`, `@bookmarks` or `@history` keyword starts, and the text after it.
fn scope(query: &str) -> (Option<Scope>, &str) {
    let (keyword, rest) = query.split_once(char::is_whitespace).unwrap_or((query, ""));
    let scope = match keyword {
        "@tabs" => Scope::Tabs,
        "@bookmarks" => Scope::Bookmarks,
        "@history" => Scope::History,
        _ => return (None, query),
    };
    (Some(scope), rest.trim())
}
