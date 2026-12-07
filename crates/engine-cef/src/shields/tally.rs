//! What the blocker did for one profile since it was last read: the requests pages made, the
//! requests it stopped, and how often each host was stopped. Counts only: the page that asked is
//! never kept. The app reads it every little while and adds it to the profile's report; private
//! windows are given a tally that nobody reads.

use std::{
    collections::HashMap,
    sync::{
        Mutex,
        atomic::{AtomicU64, Ordering},
    },
};

/// The most hosts held between two readings, so that a page asking for thousands of hosts
/// cannot make this grow without end.
const HOSTS: usize = 512;

#[derive(Default)]
pub(crate) struct ShieldTally {
    requests: AtomicU64,
    blocked: AtomicU64,
    hosts: Mutex<HashMap<String, u32>>,
}

/// What a tally held when it was read.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct TallyDelta {
    pub requests: u64,
    pub blocked: u64,
    /// Each host stopped, and how many times.
    pub hosts: Vec<(String, u32)>,
}

impl TallyDelta {
    pub fn is_empty(&self) -> bool {
        self.requests == 0 && self.blocked == 0
    }
}

impl ShieldTally {
    /// A page made a request that was not its own address.
    pub(crate) fn request(&self) {
        self.requests.fetch_add(1, Ordering::Relaxed);
    }

    /// The request for `address` was stopped.
    pub(crate) fn stopped(&self, address: &str) {
        self.blocked.fetch_add(1, Ordering::Relaxed);
        let Some(host) = url::Url::parse(address)
            .ok()
            .and_then(|url| url.host_str().map(str::to_ascii_lowercase))
        else {
            return;
        };
        let mut hosts = self.hosts.lock().unwrap_or_else(|error| error.into_inner());
        if let Some(count) = hosts.get_mut(&host) {
            *count = count.saturating_add(1);
        } else if hosts.len() < HOSTS {
            hosts.insert(host, 1);
        }
    }

    /// Takes what was counted and starts again from nothing.
    pub(crate) fn take(&self) -> TallyDelta {
        let hosts =
            std::mem::take(&mut *self.hosts.lock().unwrap_or_else(|error| error.into_inner()));
        TallyDelta {
            requests: self.requests.swap(0, Ordering::Relaxed),
            blocked: self.blocked.swap(0, Ordering::Relaxed),
            hosts: hosts.into_iter().collect(),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn counts_are_taken_once_and_hosts_are_lowercase() {
        let tally = ShieldTally::default();
        assert!(tally.take().is_empty());
        for _ in 0..5 {
            tally.request();
        }
        tally.stopped("https://Ads.Example.com/pixel.gif?x=1");
        tally.stopped("https://ads.example.com/other.js");
        tally.stopped("not an address");
        let taken = tally.take();
        assert_eq!((taken.requests, taken.blocked), (5, 3));
        assert_eq!(taken.hosts, vec![("ads.example.com".to_owned(), 2)]);
        assert!(tally.take().is_empty(), "taking starts again");
    }

    #[test]
    fn hosts_held_between_readings_are_capped() {
        let tally = ShieldTally::default();
        for n in 0..HOSTS + 100 {
            tally.stopped(&format!("https://h{n}.example/"));
        }
        let taken = tally.take();
        assert_eq!(taken.hosts.len(), HOSTS);
        assert_eq!(taken.blocked, (HOSTS + 100) as u64, "every stop is counted");
    }
}
