//! The window's answers to a run's browser data tools (`agent/tools/browser_data.rs`): the visits of
//! the profile's history and its bookmarks that hold the words asked for, and a bookmark added. The
//! reminders are answered in `reminders.rs`.

use std::sync::mpsc::Sender;

use browser_core::{Bookmark, Link, web_address};
use engine_cef::PageReply;
use gpui::Context;
use serde_json::{Value, json};

use super::agent::DataAsk;
use crate::window::BrowserWindow;

/// The most visits and bookmarks told at once.
const VISITS: usize = 60;
const BOOKMARKS: usize = 200;

impl BrowserWindow {
    pub(crate) fn answer_browser_data(
        &mut self,
        ask: DataAsk,
        reply: Sender<PageReply>,
        cx: &mut Context<Self>,
    ) {
        let answer = match ask {
            DataAsk::History(words) => {
                let offset = crate::window::local_now().offset();
                Ok(history(&self.profile.history, &words, offset))
            }
            DataAsk::Bookmarks(words) => Ok(bookmarks(&self.profile.bookmarks, &words)),
            DataAsk::AddBookmark { title, url } => self.add_bookmark(&title, &url),
            DataAsk::Reminders => Ok(self.reminders_told(cx)),
            DataAsk::AddReminder(ask) => self.add_reminder(&ask),
        };
        let _ = reply.send(answer);
    }

    fn add_bookmark(&mut self, title: &str, url: &str) -> PageReply {
        let address = web_address(url)
            .filter(|address| address.starts_with("http"))
            .ok_or_else(|| {
                "Only a web page (an http or https address) can be bookmarked.".to_owned()
            })?;
        if self.profile.is_bookmarked(&address) {
            return Ok(json!({"added": false, "already": true, "url": address}));
        }
        let title = if title.trim().is_empty() {
            address.clone()
        } else {
            title.trim().to_owned()
        };
        self.profile
            .bookmarks
            .push(Bookmark::Page(Link::new(title.clone(), address.clone())));
        self.save_profile();
        Ok(json!({"added": true, "title": title, "url": address}))
    }
}

/// Whether `text` holds every one of the words, whatever their case.
fn holds(text: &str, words: &[String]) -> bool {
    let text = text.to_lowercase();
    words.iter().all(|word| text.contains(word.as_str()))
}

fn words(text: &str) -> Vec<String> {
    text.split_whitespace().map(str::to_lowercase).collect()
}

/// The visits (the profile keeps them newest first) that hold the words, with when they were.
fn history(links: &[Link], asked: &str, offset: time::UtcOffset) -> Value {
    let words = words(asked);
    let visits: Vec<Value> = links
        .iter()
        .filter(|link| holds(&format!("{} {}", link.title, link.url), &words))
        .take(VISITS)
        .map(|link| {
            let when = link
                .visited_at
                .and_then(|at| time::OffsetDateTime::from_unix_timestamp(at as i64).ok())
                .map(|at| {
                    let at = at.to_offset(offset);
                    format!(
                        "{:04}-{:02}-{:02} {:02}:{:02}",
                        at.year(),
                        u8::from(at.month()),
                        at.day(),
                        at.hour(),
                        at.minute()
                    )
                });
            json!({"title": link.title, "url": link.url, "visited": when})
        })
        .collect();
    json!({"visits": visits, "searched": asked})
}

/// The bookmarks that hold the words, each with the folder it is in.
fn bookmarks(items: &[Bookmark], asked: &str) -> Value {
    let words = words(asked);
    let mut found = Vec::new();
    collect(items, "", &words, &mut found);
    found.truncate(BOOKMARKS);
    json!({"bookmarks": found, "searched": asked})
}

fn collect(items: &[Bookmark], folder: &str, words: &[String], found: &mut Vec<Value>) {
    for item in items {
        match item {
            Bookmark::Page(link) => {
                if holds(&format!("{} {} {folder}", link.title, link.url), words) {
                    found.push(json!({"title": link.title, "url": link.url, "folder": folder}));
                }
            }
            Bookmark::Folder {
                title,
                pages,
                folders,
            } => {
                let path = if folder.is_empty() {
                    title.clone()
                } else {
                    format!("{folder} / {title}")
                };
                for link in pages {
                    if holds(&format!("{} {} {path}", link.title, link.url), words) {
                        found.push(json!({"title": link.title, "url": link.url, "folder": path}));
                    }
                }
                collect(folders, &path, words, found);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn visit(title: &str, url: &str, at: u64) -> Link {
        let mut link = Link::new(title.to_owned(), url.to_owned());
        link.visited_at = Some(at);
        link
    }

    #[test]
    fn the_visits_that_hold_every_word_come_newest_first_with_when() {
        let links = [
            visit(
                "Electric kettles compared",
                "https://shop.example/kettles",
                1_796_900_000,
            ),
            visit("News", "https://news.example/", 1_796_800_000),
            visit(
                "Kettle descaling",
                "https://help.example/kettle",
                1_796_700_000,
            ),
        ];
        let found = history(&links, "Kettle", time::UtcOffset::UTC);
        let visits = found["visits"].as_array().unwrap();
        assert_eq!(visits.len(), 2);
        assert_eq!(visits[0]["url"], "https://shop.example/kettles");
        assert!(
            visits[0]["visited"]
                .as_str()
                .unwrap()
                .starts_with("2026-12-")
        );
        assert_eq!(
            history(&links, "", time::UtcOffset::UTC)["visits"]
                .as_array()
                .unwrap()
                .len(),
            3
        );
        assert!(
            history(&links, "kettle news", time::UtcOffset::UTC)["visits"]
                .as_array()
                .unwrap()
                .is_empty()
        );
    }

    #[test]
    fn bookmarks_are_found_in_their_folders_too() {
        let items = vec![
            Bookmark::Page(Link::new("Mail", "https://mail.example/")),
            Bookmark::Folder {
                title: "Travel".into(),
                pages: vec![Link::new("Trains", "https://rail.example/")],
                folders: vec![Bookmark::Folder {
                    title: "Hotels".into(),
                    pages: vec![Link::new("Inn", "https://inn.example/")],
                    folders: Vec::new(),
                }],
            },
        ];
        let all = bookmarks(&items, "");
        assert_eq!(all["bookmarks"].as_array().unwrap().len(), 3);
        let travel = bookmarks(&items, "travel");
        let found = travel["bookmarks"].as_array().unwrap();
        assert_eq!(found.len(), 2);
        assert_eq!(found[1]["folder"], "Travel / Hotels");
    }
}
