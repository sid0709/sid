//! Notion's own pages and search, reached the way the signed-in person's own browser reaches them: an API
//! call made from a hidden page of the site, so that Chromium sends the profile's session with it. The
//! cookies never leave the browser (the page's script hands back only the response), no page of Notion's
//! app is opened or shown, and the tab the person is looking at is left as it is. Nothing here asks for a
//! token or an OAuth grant: with no session in the profile there are no tools, and the browser does the
//! task as it always did, on the person's own sign-in.
//!
//! `channel` makes the calls and tells a signed-out answer from a busy one, `hidden` owns the hidden tab
//! the calls are made from, and this file asks whether the profile holds a session at all.

mod channel;
mod hidden;
#[cfg(test)]
mod tests;

pub(super) use channel::Channel;
pub(super) use hidden::Hidden;

use std::{
    sync::{
        Arc,
        mpsc::{self, Sender},
    },
    time::Duration,
};

use serde_json::Value;

use super::{
    Event,
    conduct::{Job, Window},
};

/// The sites Notion's app can be at: the cookie domain each is kept under, the origin its API is at, and
/// the address the cookies for it are asked for.
const SITES: [(&str, &str, &str); 2] = [
    (
        "notion.com",
        "https://app.notion.com",
        "https://app.notion.com/",
    ),
    (
        "notion.so",
        "https://www.notion.so",
        "https://www.notion.so/",
    ),
];
/// The cookies that say a person is signed in. Only their names are ever read.
const SIGNED_IN: [&str; 2] = ["token_v2", "notion_user_id"];
/// How long the window has to say what cookies there are before the run goes on without Notion's tools.
const PROBE_WAIT: Duration = Duration::from_secs(3);

/// Gives the run the tools of the person's own Notion session when the profile has one. Whatever goes
/// wrong in asking means no tools, never a failed run.
pub(super) fn attach(mut job: Job, window: &Window) -> Job {
    if let Some(origin) = signed_in(&window.events) {
        let channel = Arc::new(Channel::new(
            window.events.clone(),
            window.cancelled.clone(),
            origin,
        ));
        job.catalog.extend(job.tools.with_notion_session(channel));
    }
    job
}

/// The origin of Notion's app that the run's storage holds a session of, if any.
fn signed_in(events: &Sender<Event>) -> Option<&'static str> {
    let (reply, answer) = mpsc::channel();
    let urls = SITES.iter().map(|site| site.2.to_owned()).collect();
    events.send(Event::SessionCookies(urls, reply)).ok()?;
    origin_of(&answer.recv_timeout(PROBE_WAIT).ok()?.ok()?)
}

/// The origin of Notion's app a list of cookie names and domains (`{"cookies": [{"name", "domain"}]}`, no
/// values) shows a session for. The one under `notion.com` comes first: it is where the app lives.
fn origin_of(cookies: &Value) -> Option<&'static str> {
    let cookies = cookies["cookies"].as_array()?;
    SITES.iter().find_map(|(suffix, origin, _)| {
        cookies
            .iter()
            .any(|cookie| {
                let domain = cookie["domain"].as_str().unwrap_or_default();
                let domain = domain.trim_start_matches('.');
                SIGNED_IN.contains(&cookie["name"].as_str().unwrap_or_default())
                    && (domain == *suffix || domain.ends_with(&format!(".{suffix}")))
            })
            .then_some(*origin)
    })
}
