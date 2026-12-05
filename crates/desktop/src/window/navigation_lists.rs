//! The back and forward lists: a right click or a long press on Back or Forward lists the pages
//! that way, from the page's own history, and goes to the one chosen.

use std::{
    mem,
    sync::mpsc::{self, TryRecvError},
    time::{Duration, Instant},
};

use browser_core::TabId;
use engine_cef::PageRequest;
use gpui::{Context, Pixels, Point, Timer, Window};
use serde_json::Value;

use super::BrowserWindow;
use crate::chrome::popup::Popup;

/// How long Back or Forward is held before its list opens.
const HOLD: Duration = Duration::from_millis(450);
/// How many pages a list shows.
const SHOWN: usize = 12;
/// How long the page may take to give its list.
const ANSWER: Duration = Duration::from_secs(2);

/// A page of a back or forward list.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct HistoryEntry {
    pub(crate) id: i64,
    pub(crate) title: String,
    pub(crate) address: String,
}

#[derive(Default)]
pub(crate) struct NavigationLists {
    /// The list shown last, nearest page first.
    pub(crate) entries: Vec<HistoryEntry>,
    /// The press on Back or Forward that becomes a long press if it is held.
    pressed: Option<Instant>,
    /// A long press opened the list: the click that ends it does not go back or forward.
    held: bool,
}

impl BrowserWindow {
    /// Back or Forward was pressed: held long enough, it lists the pages that way.
    pub(crate) fn press_navigation(
        &mut self,
        back: bool,
        position: Point<Pixels>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let started = Instant::now();
        self.navigation_lists.pressed = Some(started);
        self.navigation_lists.held = false;
        cx.spawn_in(window, async move |view, cx| {
            Timer::after(HOLD).await;
            let _ = view.update_in(cx, |view, window, cx| {
                if view.navigation_lists.pressed == Some(started) {
                    view.navigation_lists.pressed = None;
                    view.navigation_lists.held = true;
                    view.show_navigation_list(back, position, window, cx);
                }
            });
        })
        .detach();
    }

    pub(crate) fn release_navigation(&mut self) {
        self.navigation_lists.pressed = None;
    }

    /// Whether a click on Back or Forward ends a long press, which does not navigate.
    pub(crate) fn take_held_navigation(&mut self) -> bool {
        mem::take(&mut self.navigation_lists.held)
    }

    /// Lists the pages back or forward of the page in front, at `position`.
    pub(crate) fn show_navigation_list(
        &mut self,
        back: bool,
        position: Point<Pixels>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let Some(tab) = self
            .tabs
            .active()
            .map(|tab| tab.id)
            .filter(|id| self.engine.has_page(*id))
        else {
            return;
        };
        let (sender, reply) = mpsc::channel();
        self.engine
            .agent_request(tab, PageRequest::NavigationHistory, sender);
        cx.spawn_in(window, async move |view, cx| {
            let deadline = Instant::now() + ANSWER;
            let history = loop {
                match reply.try_recv() {
                    Ok(answer) => break answer.ok(),
                    Err(TryRecvError::Empty) if Instant::now() < deadline => {
                        Timer::after(Duration::from_millis(20)).await;
                    }
                    _ => break None,
                }
            };
            let Some(history) = history else {
                return;
            };
            let _ = view.update_in(cx, |view, window, cx| {
                if view.tabs.active().is_none_or(|active| active.id != tab) {
                    return;
                }
                view.navigation_lists.entries = one_way(&history, back);
                if !view.navigation_lists.entries.is_empty() {
                    view.show_context(Popup::NavigationHistory(tab), position, window, cx);
                }
            });
        })
        .detach();
    }

    /// Goes to a page of a back or forward list.
    pub(crate) fn go_to_history_entry(
        &mut self,
        tab: TabId,
        entry: i64,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let (sender, _) = mpsc::channel();
        self.engine
            .agent_request(tab, PageRequest::GoToHistoryEntry(entry), sender);
        self.close_popup(window, cx);
    }
}

/// The pages one way from the current one in `Page.getNavigationHistory`'s answer, nearest
/// first.
fn one_way(history: &Value, back: bool) -> Vec<HistoryEntry> {
    let (Some(current), Some(entries)) = (
        history["currentIndex"].as_u64().map(|index| index as usize),
        history["entries"].as_array(),
    ) else {
        return Vec::new();
    };
    let entry = |value: &Value| {
        Some(HistoryEntry {
            id: value["id"].as_i64()?,
            title: value["title"]
                .as_str()
                .unwrap_or_default()
                .chars()
                .take(70)
                .collect(),
            address: value["url"].as_str()?.to_owned(),
        })
    };
    let way: Box<dyn Iterator<Item = &Value>> = if back {
        Box::new(entries.iter().take(current).rev())
    } else {
        Box::new(entries.iter().skip(current + 1))
    };
    way.filter_map(entry).take(SHOWN).collect()
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use super::one_way;

    #[test]
    fn a_list_holds_the_pages_one_way_nearest_first() {
        let history = json!({
            "currentIndex": 2,
            "entries": [
                {"id": 1, "url": "https://a.example/", "title": "A"},
                {"id": 2, "url": "https://b.example/", "title": ""},
                {"id": 3, "url": "https://c.example/", "title": "C"},
                {"id": 4, "url": "https://d.example/", "title": "D"},
            ]
        });
        let back: Vec<i64> = one_way(&history, true)
            .iter()
            .map(|entry| entry.id)
            .collect();
        assert_eq!(back, [2, 1]);
        let forward = one_way(&history, false);
        assert_eq!(forward.len(), 1);
        assert_eq!(forward[0].address, "https://d.example/");
        assert!(one_way(&json!({}), true).is_empty());
    }
}
