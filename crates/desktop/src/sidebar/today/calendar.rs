//! The calendar events the Today rail shows (docs/full-agent-harness.md §4.6): the next two days of
//! the own calendar of each Google account signed in to the profile. The harness reads them through
//! the calendar skill with the browser's sign-in and no page (`sid_harness::connect::agenda`,
//! docs/connected-apps.md §10.2), on a thread of its own, while a Full Agent shows the rail: every
//! fifteen minutes (two after a read failed). They are kept in memory only, once for each profile. A
//! private window reads none, and none is read while the person has the calendar skill off.

use std::{
    collections::HashMap,
    time::{Duration, Instant},
};

use gpui::{Context, Global};
use sid_harness::{connect, mission::agenda::Event};

use crate::window::BrowserWindow;

/// How often the calendar is read again.
const EVERY: Duration = Duration::from_secs(15 * 60);
/// How soon after a read that failed.
const RETRY: Duration = Duration::from_secs(2 * 60);

/// A profile's calendar as last read.
#[derive(Default)]
struct Calendar {
    events: Vec<Event>,
    /// Whether a Google account is signed in whose calendar is read.
    connected: bool,
    next_read: Option<Instant>,
    reading: bool,
}

#[derive(Default)]
struct Calendars(HashMap<u64, Calendar>);

impl Global for Calendars {}

impl BrowserWindow {
    /// The profile's events as last read, and whether a calendar is connected. A read begins in the
    /// background when one is due; what it finds is shown at the rail's next refresh.
    pub(super) fn calendar(&mut self, profile: u64, cx: &mut Context<Self>) -> (Vec<Event>, bool) {
        let (shown, due) = {
            let calendar = cx
                .default_global::<Calendars>()
                .0
                .entry(profile)
                .or_default();
            let due = !calendar.reading && calendar.next_read.is_none_or(|at| Instant::now() >= at);
            ((calendar.events.clone(), calendar.connected), due)
        };
        if !due {
            return shown;
        }
        let Some(mut port) = self.session_port() else {
            return shown;
        };
        let on = crate::sidebar::agent::skills_on(&self.profile.preferences);
        let offset = crate::window::local_now().offset();
        let (done, read) = futures::channel::oneshot::channel();
        let started = std::thread::Builder::new()
            .name("today-calendar".into())
            .spawn(move || {
                let _ = done.send(connect::agenda(&mut *port, &on, offset));
            });
        if started.is_err() {
            return shown;
        }
        cx.default_global::<Calendars>()
            .0
            .entry(profile)
            .or_default()
            .reading = true;
        cx.spawn(async move |_, cx| {
            let read = read.await;
            let _ = cx.update(|cx| {
                let calendar = cx
                    .default_global::<Calendars>()
                    .0
                    .entry(profile)
                    .or_default();
                calendar.reading = false;
                match read {
                    Ok(Ok(read)) => {
                        calendar.connected = read.connected;
                        calendar.events = read.events;
                        calendar.next_read = Some(Instant::now() + EVERY);
                    }
                    Ok(Err(error)) => {
                        eprintln!("Sid: could not read the calendar for Today: {error}");
                        calendar.next_read = Some(Instant::now() + RETRY);
                    }
                    Err(_) => calendar.next_read = Some(Instant::now() + RETRY),
                }
            });
        })
        .detach();
        shown
    }
}
