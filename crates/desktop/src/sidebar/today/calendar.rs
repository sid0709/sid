//! The calendar events the Today rail shows (docs/full-agent-harness.md §4.6): the next two days of the primary
//! calendar of each Google account that granted it. They are read in the background while a Full Agent shows the
//! rail, every fifteen minutes (two after a read failed), and kept in memory only, once for each profile. A private
//! window reads none.

use std::{
    collections::HashMap,
    time::{Duration, Instant},
};

use gpui::{AppContext as _, Context, Global};
use sid_harness::mission::agenda::{Event, HORIZON_MS};
use time::UtcOffset;

use crate::{
    private_data::{Change, Record, RecordKind, Store},
    window::BrowserWindow,
};

/// How often the calendar is read again.
const EVERY: Duration = Duration::from_secs(15 * 60);
/// How soon after a read that failed.
const RETRY: Duration = Duration::from_secs(2 * 60);

/// A profile's calendar as last read.
#[derive(Default)]
struct Calendar {
    events: Vec<Event>,
    /// Whether an account granted its calendar.
    connected: bool,
    next_read: Option<Instant>,
    reading: bool,
}

#[derive(Default)]
struct Calendars(HashMap<u64, Calendar>);

impl Global for Calendars {}

impl BrowserWindow {
    /// The profile's events as last read, and whether a calendar is connected. A read begins in the background when
    /// one is due; what it finds is shown at the rail's next refresh.
    pub(super) fn calendar(&mut self, profile: u64, cx: &mut Context<Self>) -> (Vec<Event>, bool) {
        let store = self.private_store();
        let calendar = cx
            .default_global::<Calendars>()
            .0
            .entry(profile)
            .or_default();
        let shown = (calendar.events.clone(), calendar.connected);
        let due = !calendar.reading && calendar.next_read.is_none_or(|at| Instant::now() >= at);
        let Some(store) = store.filter(|_| due) else {
            return shown;
        };
        calendar.reading = true;
        let offset = crate::window::local_now().offset();
        cx.spawn(async move |_, cx| {
            let read = cx
                .background_spawn(async move { read(&store, offset) })
                .await;
            let _ = cx.update(|cx| {
                let calendar = cx
                    .default_global::<Calendars>()
                    .0
                    .entry(profile)
                    .or_default();
                calendar.reading = false;
                match read {
                    Ok((connected, events)) => {
                        calendar.connected = connected;
                        calendar.events = events;
                        calendar.next_read = Some(Instant::now() + EVERY);
                    }
                    Err(error) => {
                        eprintln!("Sid: could not read the calendar for Today: {error}");
                        calendar.next_read = Some(Instant::now() + RETRY);
                    }
                }
            });
        })
        .detach();
        shown
    }
}

/// The events of every account that granted its calendar, by when they start, and whether any did. An account that
/// cannot be read is passed over; the read fails only when none of those that granted it could be.
fn read(store: &Store, offset: UtcOffset) -> Result<(bool, Vec<Event>), String> {
    let hours = i64::try_from(HORIZON_MS / (60 * 60 * 1000)).unwrap_or(48);
    let (mut read_one, mut events, mut failed) = (false, Vec::new(), None);
    for summary in store
        .summaries()?
        .into_iter()
        .filter(|summary| summary.kind == RecordKind::Google)
    {
        let Some(Record::Google(mut account)) = store.entry(&summary.id)? else {
            continue;
        };
        let upcoming = match account.upcoming_events(hours, offset) {
            Ok(Some(upcoming)) => upcoming,
            Ok(None) => continue,
            // It granted its calendar, which could not be read now.
            Err(error) => {
                failed = Some(error);
                continue;
            }
        };
        read_one = true;
        // Two accounts may hold the same meeting: each line is told by its account too.
        events.extend(upcoming.events.into_iter().map(|mut event| {
            event.id = format!("{}:{}", summary.id, event.id);
            event
        }));
        if upcoming.renewed {
            store.update(Change::Save {
                id: Some(summary.id),
                record: Record::Google(account),
            })?;
        }
    }
    match failed {
        Some(error) if !read_one => Err(error),
        _ => {
            events.sort_by_key(|event| event.starts_ms);
            Ok((read_one, events))
        }
    }
}
