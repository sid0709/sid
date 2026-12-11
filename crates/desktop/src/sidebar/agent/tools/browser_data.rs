//! The person's own browser data as tools of a run: the pages they visited (the history, with the
//! day and time of each visit), their bookmarks, and a bookmark to add. The window answers from the
//! profile (`sidebar/browser_data.rs`). A window that keeps nothing (private, guest) has none.

use std::{
    sync::mpsc::{self, Sender},
    time::Duration,
};

use serde_json::Value;
use sid_harness::{resource::ResourceKind, tools::Tool};

use super::super::{DataAsk, Event};

pub(super) const HISTORY: &str = "browser-history";
pub(super) const BOOKMARKS: &str = "browser-bookmarks";
pub(super) const ADD_BOOKMARK: &str = "browser-bookmark-add";

/// How long the window is given to answer.
const WAIT: Duration = Duration::from_secs(10);

pub(super) fn catalog() -> Vec<Tool> {
    let tool = |id: &str, title: &str, description: &str| Tool {
        id: id.into(),
        title: title.into(),
        description: description.into(),
        kind: ResourceKind::App,
        reaches: Vec::new(),
    };
    vec![
        tool(
            HISTORY,
            "Browser · history",
            "Search the person's browsing history in this browser (the pages they visited, the newest first, with the day and time \
             of each visit): {\"words\": \"words the page's title or address holds\"}. Empty words give the latest visits. Answers \
             with up to 60 visits: the title, the address and when. Use it for \"the page I saw yesterday\", \"what did I read \
             about…\", or to find a page to open again.",
        ),
        tool(
            BOOKMARKS,
            "Browser · bookmarks",
            "List or search the person's bookmarks in this browser: {\"words\": \"words the title, the address or the folder \
             holds\"}. Empty words list them all (up to 200). Each comes with its title, its address and its folder. Open one with \
             the browser's own actions (go to its address, or a new tab).",
        ),
        tool(
            ADD_BOOKMARK,
            "Browser · add a bookmark",
            "Bookmark a web page for the person: {\"url\": \"the page's https:// address\", \"title\": \"its name\"}. The person is \
             asked first. A page already bookmarked is left as it is.",
        ),
    ]
}

/// What the tool `id` asks, from the model's arguments.
pub(super) fn request(id: &str, arguments: &Value) -> Result<DataAsk, String> {
    let text = |key: &str| {
        arguments[key]
            .as_str()
            .unwrap_or_default()
            .trim()
            .to_owned()
    };
    match id {
        HISTORY => Ok(DataAsk::History(text("words"))),
        BOOKMARKS => Ok(DataAsk::Bookmarks(text("words"))),
        ADD_BOOKMARK => {
            let url = text("url");
            if url.is_empty() {
                return Err("Give the page's address as {\"url\": \"https://...\"}.".into());
            }
            Ok(DataAsk::AddBookmark {
                title: text("title"),
                url,
            })
        }
        _ => Err("The tool is unavailable in this run.".into()),
    }
}

/// Asks the window, and says what it answered.
pub(super) fn ask(events: &Sender<Event>, ask: DataAsk) -> Result<String, String> {
    let (send, receive) = mpsc::channel();
    events
        .send(Event::BrowserData(ask, send))
        .map_err(|_| "The browser is unavailable to this run.".to_owned())?;
    let answer = receive
        .recv_timeout(WAIT)
        .map_err(|_| "The browser did not answer.".to_owned())??;
    serde_json::to_string_pretty(&answer).map_err(|error| error.to_string())
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use super::*;

    #[test]
    fn the_arguments_say_what_is_asked_and_an_address_is_needed_to_bookmark() {
        assert_eq!(
            request(HISTORY, &json!({"words": " kettle  "})),
            Ok(DataAsk::History("kettle".into()))
        );
        assert_eq!(
            request(BOOKMARKS, &json!({})),
            Ok(DataAsk::Bookmarks(String::new()))
        );
        assert_eq!(
            request(
                ADD_BOOKMARK,
                &json!({"url": "https://example.com/", "title": "Example"})
            ),
            Ok(DataAsk::AddBookmark {
                title: "Example".into(),
                url: "https://example.com/".into()
            })
        );
        assert!(request(ADD_BOOKMARK, &json!({"title": "No address"})).is_err());
        assert!(request("other", &json!({})).is_err());
        assert_eq!(catalog().len(), 3);
    }
}
