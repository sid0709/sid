//! Clearing the cookies made inside a time range. DevTools clears all cookies or none, but the
//! cookie manager lists each one with the time it was created and deletes the ones a visitor
//! names, which is what a range needs. The rule for which cookies are in a range is
//! `browser_core::cookie_created_since`; this only walks Chromium's cookies and applies it.

use std::sync::{
    Arc, Mutex,
    atomic::{AtomicBool, AtomicUsize, Ordering},
    mpsc::{self, Receiver, Sender},
};

use cef::*;
use serde_json::json;

use crate::PageReply;

/// Counts the cookies deleted, and answers once the last visitor holding it is let go: Chromium
/// lets go of a visitor when it has been through every cookie, or at once when there are none.
/// Chromium may let go on a thread other than the one that made the visitor, so it is atomic.
struct Tally {
    deleted: AtomicUsize,
    /// Chromium would not list the cookies of one of the stores.
    unreadable: AtomicBool,
    stores: Vec<CookieManager>,
    answer: Sender<PageReply>,
}

impl Drop for Tally {
    fn drop(&mut self) {
        // The cookie store writes to disk every so often, and a crash before it does brings the
        // deleted cookies back.
        for store in &self.stores {
            store.flush_store(None);
        }
        let _ = self
            .answer
            .send(if self.unreadable.load(Ordering::Acquire) {
                Err("Chromium would not let Sid look through the cookies.".into())
            } else {
                Ok(json!({ "deleted": self.deleted.load(Ordering::Acquire) }))
            });
    }
}

wrap_cookie_visitor! {
    struct RangeVisitor { since: u64, tally: Arc<Tally> }

    impl CookieVisitor {
        fn visit(
            &self,
            cookie: Option<&Cookie>,
            _count: i32,
            _total: i32,
            delete_cookie: Option<&mut i32>,
        ) -> i32 {
            if let (Some(cookie), Some(delete)) = (cookie, delete_cookie)
                && browser_core::cookie_created_since(cookie.creation.val, self.since)
            {
                *delete = 1;
                self.tally.deleted.fetch_add(1, Ordering::AcqRel);
            }
            // Goes on to the next cookie: stopping here would leave the rest unlooked at.
            1
        }
    }
}

/// Deletes the cookies created since `since` (seconds since 1970) in each of `contexts`. The
/// receiver is answered with how many were deleted once Chromium has been through them all.
pub(crate) fn clear_since(contexts: &[RequestContext], since: u64) -> Receiver<PageReply> {
    let (answer, receiver) = mpsc::channel();
    let stores: Vec<_> = contexts
        .iter()
        .filter_map(|context| context.cookie_manager(None))
        .collect();
    if stores.len() != contexts.len() {
        let _ = answer.send(Err("Chromium has no cookie store for this profile.".into()));
        return receiver;
    }
    let tally = Arc::new(Tally {
        deleted: AtomicUsize::new(0),
        unreadable: AtomicBool::new(false),
        stores: stores.clone(),
        answer,
    });
    for store in &stores {
        let mut visitor = RangeVisitor::new(since, tally.clone());
        if store.visit_all_cookies(Some(&mut visitor)) == 0 {
            tally.unreadable.store(true, Ordering::Release);
        }
    }
    // Each visitor holds the tally while Chromium goes through the cookies. The last holder to
    // let go makes the answer: this reference only if Chromium is already done with them all.
    drop(tally);
    receiver
}

/// The names and domains of the cookies a store would send to some addresses, never their values.
/// It answers once the last visitor holding it is let go, as `Tally` does.
struct Names {
    found: Mutex<Vec<(String, String)>>,
    unreadable: AtomicBool,
    answer: Sender<PageReply>,
}

impl Drop for Names {
    fn drop(&mut self) {
        let found = self
            .found
            .lock()
            .map(|found| found.clone())
            .unwrap_or_default();
        let _ = self
            .answer
            .send(if self.unreadable.load(Ordering::Acquire) {
                Err("Chromium would not let Sid look through the cookies.".into())
            } else {
                Ok(json!({
                    "cookies": found
                        .into_iter()
                        .map(|(name, domain)| json!({ "name": name, "domain": domain }))
                        .collect::<Vec<_>>()
                }))
            });
    }
}

wrap_cookie_visitor! {
    struct NameVisitor { names: Arc<Names> }

    impl CookieVisitor {
        fn visit(
            &self,
            cookie: Option<&Cookie>,
            _count: i32,
            _total: i32,
            _delete_cookie: Option<&mut i32>,
        ) -> i32 {
            // Only the name and the domain are kept: the value is never read out of the cookie.
            if let (Some(cookie), Ok(mut found)) = (cookie, self.names.found.lock()) {
                found.push((cookie.name.to_string(), cookie.domain.to_string()));
            }
            1
        }
    }
}

/// Answers `answer` with the names and domains of the cookies `context` would send to each of
/// `urls`, HttpOnly ones included, so that a caller can tell whether a session exists without
/// ever holding what makes it one.
pub(crate) fn names(context: &RequestContext, urls: &[String], answer: Sender<PageReply>) {
    let Some(store) = context.cookie_manager(None) else {
        let _ = answer.send(Err("Chromium has no cookie store for this profile.".into()));
        return;
    };
    let names = Arc::new(Names {
        found: Mutex::new(Vec::new()),
        unreadable: AtomicBool::new(false),
        answer,
    });
    for url in urls {
        let mut visitor = NameVisitor::new(names.clone());
        if store.visit_url_cookies(Some(&CefString::from(url.as_str())), 1, Some(&mut visitor)) == 0
        {
            names.unreadable.store(true, Ordering::Release);
        }
    }
    // Each visitor holds the names while Chromium goes through the cookies: the answer is made by
    // the last holder to let go, this reference only if Chromium is already done with them all.
    drop(names);
}

/// One cookie the profile would send, including the value. Held only until the session script's
/// request is made; callers must not put the value where a model can read it.
#[derive(Clone)]
struct SessionCookie {
    name: String,
    value: String,
    domain: String,
    path: String,
}

/// The profile's cookies, values included, answered once the last visitor is let go.
struct SessionList {
    found: Mutex<Vec<SessionCookie>>,
    unreadable: AtomicBool,
    answer: Sender<PageReply>,
}

impl Drop for SessionList {
    fn drop(&mut self) {
        let found = self
            .found
            .lock()
            .map(|found| found.clone())
            .unwrap_or_default();
        let _ = self
            .answer
            .send(if self.unreadable.load(Ordering::Acquire) {
                Err("Chromium would not let Sid look through the cookies.".into())
            } else {
                Ok(json!({
                    "cookies": found.into_iter().map(|cookie| json!({
                        "name": cookie.name,
                        "value": cookie.value,
                        "domain": cookie.domain,
                        "path": cookie.path,
                    })).collect::<Vec<_>>()
                }))
            });
    }
}

wrap_cookie_visitor! {
    struct SessionVisitor { list: Arc<SessionList> }

    impl CookieVisitor {
        fn visit(
            &self,
            cookie: Option<&Cookie>,
            _count: i32,
            _total: i32,
            _delete_cookie: Option<&mut i32>,
        ) -> i32 {
            if let (Some(cookie), Ok(mut found)) = (cookie, self.list.found.lock()) {
                let path = cookie.path.to_string();
                found.push(SessionCookie {
                    name: cookie.name.to_string(),
                    value: cookie.value.to_string(),
                    domain: cookie.domain.to_string(),
                    path: if path.is_empty() { "/".into() } else { path },
                });
            }
            1
        }
    }
}

/// Answers `answer` with every cookie in `context`, HttpOnly ones included. The tab in front is
/// not involved: a start page has no document, and the profile's store still holds the login.
pub(crate) fn session(context: &RequestContext, answer: Sender<PageReply>) {
    let Some(store) = context.cookie_manager(None) else {
        let _ = answer.send(Err("Chromium has no cookie store for this profile.".into()));
        return;
    };
    let list = Arc::new(SessionList {
        found: Mutex::new(Vec::new()),
        unreadable: AtomicBool::new(false),
        answer,
    });
    let mut visitor = SessionVisitor::new(list.clone());
    if store.visit_all_cookies(Some(&mut visitor)) == 0 {
        list.unreadable.store(true, Ordering::Release);
    }
    drop(list);
}
