//! Web notifications on Linux, shown by the desktop's notification server
//! (`org.freedesktop.Notifications`) through `platform_linux`. The server has no subtitle, so the
//! site's host is the first line of the body: a page cannot pass its text off as Sid's own.
#![cfg_attr(not(target_os = "linux"), allow(dead_code))]

use std::{
    collections::HashMap,
    sync::{LazyLock, Mutex, Once},
    thread,
};

use platform_linux::notifications;

/// The longest title and body shown, in characters; a page may send far more.
const MAX_TITLE: usize = 200;
const MAX_BODY: usize = 1000;
/// How many tags are remembered to replace their notification in place.
const MAX_TAGS: usize = 64;

/// The id the server gave the last notification of each tag, so the next one with the same tag
/// replaces it.
static SHOWN: LazyLock<Mutex<HashMap<String, u32>>> = LazyLock::new(Mutex::default);

pub(super) fn show(site: &str, title: &str, body: &str, group: Option<&str>) {
    let (summary, text) = compose(site, title, body);
    let group = group.map(str::to_owned);
    // The call waits for the desktop's answer, which must not hold up the window.
    let started = thread::Builder::new()
        .name("notification".into())
        .spawn(move || {
            let replaces = group.as_deref().and_then(known).unwrap_or(0);
            match notifications::show("Sid", &summary, &text, replaces) {
                Ok(id) => {
                    if let Some(group) = group {
                        remember(group, id);
                    }
                }
                Err(error) => {
                    static REPORTED: Once = Once::new();
                    REPORTED.call_once(|| {
                        eprintln!("Sid: a web notification was not shown: {error}");
                    });
                }
            }
        });
    if started.is_err() {
        eprintln!("Sid: could not start a thread to show a notification.");
    }
}

/// The summary and the body: the site's host on the first line of the body, then the page's text.
fn compose(site: &str, title: &str, body: &str) -> (String, String) {
    let clip = |text: &str, limit: usize| text.trim().chars().take(limit).collect::<String>();
    let site = clip(site, 120);
    let body = clip(body, MAX_BODY);
    let text = if body.is_empty() {
        site
    } else {
        format!("{site}\n{body}")
    };
    (clip(title, MAX_TITLE), text)
}

fn known(group: &str) -> Option<u32> {
    SHOWN
        .lock()
        .unwrap_or_else(|error| error.into_inner())
        .get(group)
        .copied()
}

fn remember(group: String, id: u32) {
    let mut shown = SHOWN.lock().unwrap_or_else(|error| error.into_inner());
    if shown.len() >= MAX_TAGS && !shown.contains_key(&group) {
        shown.clear();
    }
    shown.insert(group, id);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_site_is_the_first_line_of_the_body() {
        let (summary, text) = compose("example.com", "New message", "Hello there");
        assert_eq!(summary, "New message");
        assert_eq!(text, "example.com\nHello there");
        let (_, only_site) = compose("example.com", "Ping", "  ");
        assert_eq!(only_site, "example.com");
    }

    #[test]
    fn a_page_cannot_send_an_enormous_notification() {
        let long = "x".repeat(10_000);
        let (summary, text) = compose("example.com", &long, &long);
        assert_eq!(summary.chars().count(), MAX_TITLE);
        assert!(text.chars().count() <= MAX_BODY + 121);
    }

    #[test]
    fn a_tag_replaces_its_notification_and_the_memory_is_bounded() {
        remember("chat".into(), 7);
        assert_eq!(known("chat"), Some(7));
        remember("chat".into(), 9);
        assert_eq!(known("chat"), Some(9));
        for number in 0..=MAX_TAGS {
            remember(format!("tag-{number}"), number as u32 + 1);
        }
        assert!(SHOWN.lock().unwrap().len() <= MAX_TAGS);
        assert_eq!(known("never-shown"), None);
    }
}
