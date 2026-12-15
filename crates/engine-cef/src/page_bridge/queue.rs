//! The queue of reports that wait for the window that holds the page.

use std::{cell::RefCell, collections::HashMap, time::Instant};

use browser_core::TabId;
use cef::*;

use super::event::{secure_origin, web_link};
use super::{
    MAX_GESTURE_POINTS, MAX_PASSWORD, MAX_PENDING, MESSAGE, NOTIFICATION_INTERVAL, PageEvent, STALE,
};

pub(super) struct Pending {
    browser: i32,
    pub(super) event: PageEvent,
    at: Instant,
}

#[derive(Default)]
pub(super) struct Queue {
    pub(super) pending: Vec<Pending>,
    last_notification: HashMap<i32, Instant>,
}

impl Queue {
    pub(super) fn push(&mut self, browser: i32, event: PageEvent, now: Instant) {
        self.pending
            .retain(|item| now.duration_since(item.at) < STALE);
        self.last_notification
            .retain(|_, at| now.duration_since(*at) < NOTIFICATION_INTERVAL);
        match event {
            PageEvent::Notification { .. } => {
                if self.last_notification.contains_key(&browser) {
                    return;
                }
                self.last_notification.insert(browser, now);
            }
            // Only the latest playback state matters, so it replaces any still waiting.
            PageEvent::Media { .. } => self.pending.retain(|item| {
                item.browser != browser || !matches!(item.event, PageEvent::Media { .. })
            }),
            // Only the latest sign-in a page sent is offered.
            PageEvent::Login { .. } => self.pending.retain(|item| {
                item.browser != browser || !matches!(item.event, PageEvent::Login { .. })
            }),
            PageEvent::NewPassword { .. } => self.pending.retain(|item| {
                item.browser != browser || !matches!(item.event, PageEvent::NewPassword { .. })
            }),
            PageEvent::FillField { .. } => self.pending.retain(|item| {
                item.browser != browser || !matches!(item.event, PageEvent::FillField { .. })
            }),
            // The button going down and coming up both count, in order.
            PageEvent::Gesture { .. } => {}
            // Only the link held last is previewed.
            PageEvent::Peek { .. } => self.pending.retain(|item| {
                item.browser != browser || !matches!(item.event, PageEvent::Peek { .. })
            }),
            // Only the zoom the page is at now matters, but its order with the other reports
            // does not: the latest replaces any still waiting.
            PageEvent::Zoom { .. } => self.pending.retain(|item| {
                item.browser != browser || !matches!(item.event, PageEvent::Zoom { .. })
            }),
        }
        if self
            .pending
            .iter()
            .filter(|item| item.browser == browser)
            .count()
            < MAX_PENDING
        {
            self.pending.push(Pending {
                browser,
                event,
                at: now,
            });
        }
    }

    pub(super) fn take(
        &mut self,
        tab_for: impl Fn(i32) -> Option<TabId>,
    ) -> Vec<(TabId, PageEvent)> {
        if self.pending.is_empty() {
            return Vec::new();
        }
        let mut taken = Vec::new();
        let mut kept = Vec::new();
        for item in std::mem::take(&mut self.pending) {
            match tab_for(item.browser) {
                Some(tab) => taken.push((tab, item.event)),
                None => kept.push(item),
            }
        }
        self.pending = kept;
        taken
    }
}

thread_local! {
    static QUEUE: RefCell<Queue> = RefCell::default();
}

/// Queues a bridge message from a page's renderer. Returns whether the message was the bridge's.
pub(crate) fn receive(browser: &Browser, frame: &Frame, message: &ProcessMessage) -> bool {
    if CefString::from(&message.name()).to_string() != MESSAGE {
        return false;
    }
    let payload = message
        .argument_list()
        .map(|args| CefString::from(&args.string(0)).to_string())
        .unwrap_or_default();
    if frame.is_main() != 1 {
        return true;
    }
    let Ok(mut event) = serde_json::from_str::<PageEvent>(&payload) else {
        return true;
    };
    let address = CefString::from(&frame.url()).to_string();
    match &mut event {
        PageEvent::Notification { site, .. } => {
            // The renderer is not trusted with the permission: the site's setting is checked here.
            let host = url::Url::parse(&address)
                .ok()
                .and_then(|address| address.host_str().map(str::to_owned));
            match host {
                Some(host) if notifications_allowed(browser, &address) => *site = host,
                _ => return true,
            }
        }
        PageEvent::Login {
            origin, password, ..
        } => match secure_origin(&address) {
            Some(secure) if !password.is_empty() && password.chars().count() <= MAX_PASSWORD => {
                *origin = secure;
            }
            _ => return true,
        },
        PageEvent::NewPassword { origin } | PageEvent::FillField { origin, .. } => {
            match secure_origin(&address) {
                Some(secure) => *origin = secure,
                None => return true,
            }
        }
        PageEvent::Media { .. } => {}
        PageEvent::Gesture { phase, points, .. } => {
            if !matches!(phase.as_str(), "down" | "up" | "cancel") {
                return true;
            }
            points.truncate(MAX_GESTURE_POINTS);
        }
        PageEvent::Peek { address } => match web_link(address) {
            Some(link) => *address = link,
            None => return true,
        },
        PageEvent::Zoom { .. } => {}
    }
    event.clip();
    let id = browser.identifier();
    QUEUE.with_borrow_mut(|queue| queue.push(id, event, Instant::now()));
    true
}

/// Takes the queued reports of the pages `tab_for` knows, as the tabs it names.
pub(crate) fn take(tab_for: impl Fn(i32) -> Option<TabId>) -> Vec<(TabId, PageEvent)> {
    QUEUE.with_borrow_mut(|queue| queue.take(tab_for))
}

fn notifications_allowed(browser: &Browser, address: &str) -> bool {
    let address = CefString::from(address);
    let Some(context) = browser.host().and_then(|host| host.request_context()) else {
        return false;
    };
    context.content_setting(
        Some(&address),
        Some(&address),
        ContentSettingTypes::NOTIFICATIONS,
    ) == ContentSettingValues::ALLOW
}
