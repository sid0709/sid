use std::{collections::HashSet, time::Duration};

use browser_core::{
    Bookmark, Link, NEW_TAB, SearchEngine, TabId, instant_answer, resolve_address_with_search,
    search_address,
};
use gpui::{
    AppContext as _, ClipboardItem, Context, Focusable as _, Task, Timer, Window, point, px,
};

use super::{BrowserWindow, address_actions, visible_address};
use crate::chrome::popup::Popup;

mod local;
mod open;
mod request;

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
    },
    Answer {
        question: String,
        answer: String,
    },
    Command(usize),
    Ask(String),
}

impl Suggestion {
    pub(crate) fn label(&self) -> String {
        match self {
            Self::Search(query) => query.clone(),
            Self::Bookmark(link) | Self::History(link) => {
                if link.title.is_empty() {
                    link.url.clone()
                } else {
                    link.title.clone()
                }
            }
            Self::Tab { title, address, .. } => {
                if title.is_empty() {
                    address.clone()
                } else {
                    title.clone()
                }
            }
            Self::Answer { question, answer } => format!("{question} = {answer}"),
            Self::Command(index) => address_actions::COMMANDS[*index].label.to_owned(),
            Self::Ask(text) => format!("Ask Sid: {text}"),
        }
    }

    pub(crate) fn glyph(&self) -> &'static str {
        match self {
            Self::Search(_) => "search",
            Self::Bookmark(_) => "bookmark",
            Self::History(_) => "history",
            Self::Tab { .. } => "globe",
            Self::Answer { .. } => "sliders",
            Self::Command(_) => "gear-fill",
            Self::Ask(_) => "sid-mark",
        }
    }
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
