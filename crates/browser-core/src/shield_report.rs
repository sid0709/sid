//! What the blocker stopped, kept by day for the privacy report: how many requests pages made,
//! how many were stopped, and which hosts were stopped most often. One small file a profile.
//! Only counts and the stopped hosts are kept, never the pages that asked for them, and a
//! private window adds nothing.

use std::{
    collections::BTreeMap,
    fs,
    io::{self, Write as _},
    ops::Bound,
    path::Path,
};

use serde::{Deserialize, Serialize};

/// How many days the report remembers.
pub const REPORT_DAYS: usize = 90;

/// How many hosts one day keeps: the ones stopped most often.
const HOSTS_PER_DAY: usize = 40;

/// One day: requests made, requests stopped, and how often each host was stopped.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct ShieldDay {
    pub requests: u64,
    pub blocked: u64,
    pub hosts: BTreeMap<String, u32>,
}

/// The blocker's days by date (`2026-12-05`), which sort as time does.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct ShieldReport {
    pub days: BTreeMap<String, ShieldDay>,
}

impl ShieldReport {
    /// Adds what the blocker did to `day`, then forgets the days past the limit and, within the
    /// day, the hosts stopped least.
    pub fn add<I>(&mut self, day: &str, requests: u64, blocked: u64, hosts: I)
    where
        I: IntoIterator<Item = (String, u32)>,
    {
        let entry = self.days.entry(day.to_owned()).or_default();
        entry.requests += requests;
        entry.blocked += blocked;
        for (host, count) in hosts {
            let total = entry.hosts.entry(host).or_default();
            *total = total.saturating_add(count);
        }
        if entry.hosts.len() > HOSTS_PER_DAY {
            let mut ranked: Vec<_> = std::mem::take(&mut entry.hosts).into_iter().collect();
            ranked.sort_by(|a, b| b.1.cmp(&a.1).then_with(|| a.0.cmp(&b.0)));
            ranked.truncate(HOSTS_PER_DAY);
            entry.hosts = ranked.into_iter().collect();
        }
        while self.days.len() > REPORT_DAYS {
            self.days.pop_first();
        }
    }

    /// The days from the date `first` on.
    fn since<'a>(
        &'a self,
        first: &str,
    ) -> impl Iterator<Item = (&'a String, &'a ShieldDay)> + use<'a> {
        self.days
            .range::<str, _>((Bound::Included(first), Bound::Unbounded))
    }

    /// Requests stopped, and requests made, from the date `first` on.
    pub fn totals_since(&self, first: &str) -> (u64, u64) {
        self.since(first)
            .fold((0, 0), |(blocked, requests), (_, day)| {
                (blocked + day.blocked, requests + day.requests)
            })
    }

    /// The hosts stopped most often from the date `first` on, most first.
    pub fn top_hosts_since(&self, first: &str, limit: usize) -> Vec<(String, u64)> {
        let mut all: BTreeMap<&str, u64> = BTreeMap::new();
        for (_, day) in self.since(first) {
            for (host, count) in &day.hosts {
                *all.entry(host).or_default() += u64::from(*count);
            }
        }
        let mut ranked: Vec<_> = all
            .into_iter()
            .map(|(host, count)| (host.to_owned(), count))
            .collect();
        ranked.sort_by(|a, b| b.1.cmp(&a.1).then_with(|| a.0.cmp(&b.0)));
        ranked.truncate(limit);
        ranked
    }

    /// The date and the requests stopped of each day from `first` on, oldest first. A day with
    /// nothing recorded is not listed.
    pub fn blocked_by_day(&self, first: &str) -> Vec<(&str, u64)> {
        self.since(first)
            .map(|(date, day)| (date.as_str(), day.blocked))
            .collect()
    }

    pub fn is_empty(&self) -> bool {
        self.days.is_empty()
    }

    /// The report in a file; an empty one when there is none or it cannot be read.
    pub fn read(path: &Path) -> Self {
        fs::read(path)
            .ok()
            .and_then(|bytes| serde_json::from_slice(&bytes).ok())
            .unwrap_or_default()
    }

    /// Writes the report whole or not at all.
    pub fn write(&self, path: &Path) -> io::Result<()> {
        let folder = path.parent().unwrap_or_else(|| Path::new("."));
        fs::create_dir_all(folder)?;
        let mut file = tempfile::NamedTempFile::new_in(folder)?;
        file.write_all(&serde_json::to_vec(self).map_err(io::Error::other)?)?;
        file.persist(path).map_err(|error| error.error)?;
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn hosts(list: &[(&str, u32)]) -> Vec<(String, u32)> {
        list.iter().map(|(host, n)| ((*host).into(), *n)).collect()
    }

    #[test]
    fn a_day_adds_up_what_the_blocker_did() {
        let mut report = ShieldReport::default();
        report.add(
            "2026-12-05",
            100,
            20,
            hosts(&[("ads.example", 12), ("t.example", 8)]),
        );
        report.add("2026-12-05", 50, 5, hosts(&[("ads.example", 3)]));
        let day = &report.days["2026-12-05"];
        assert_eq!((day.requests, day.blocked), (150, 25));
        assert_eq!(day.hosts["ads.example"], 15);
        assert_eq!(report.totals_since("2026-12-05"), (25, 150));
    }

    #[test]
    fn a_day_keeps_only_the_hosts_stopped_most() {
        let mut report = ShieldReport::default();
        let many: Vec<_> = (0..HOSTS_PER_DAY as u32 + 10)
            .map(|n| (format!("h{n:03}.example"), n + 1))
            .collect();
        report.add("2026-12-05", 1000, 500, many);
        let kept = &report.days["2026-12-05"].hosts;
        assert_eq!(kept.len(), HOSTS_PER_DAY);
        assert!(kept.contains_key("h049.example") && !kept.contains_key("h000.example"));
    }

    #[test]
    fn totals_and_hosts_count_from_a_date_on() {
        let mut report = ShieldReport::default();
        report.add("2026-12-01", 10, 4, hosts(&[("old.example", 4)]));
        report.add(
            "2026-12-04",
            20,
            6,
            hosts(&[("a.example", 5), ("b.example", 1)]),
        );
        report.add(
            "2026-12-05",
            30,
            9,
            hosts(&[("a.example", 2), ("c.example", 7)]),
        );
        assert_eq!(report.totals_since("2026-12-04"), (15, 50));
        assert_eq!(report.totals_since("2026-12-06"), (0, 0));
        assert_eq!(
            report.top_hosts_since("2026-12-04", 2),
            vec![("a.example".to_owned(), 7), ("c.example".to_owned(), 7)]
        );
        assert_eq!(
            report.blocked_by_day("2026-12-02"),
            vec![("2026-12-04", 6), ("2026-12-05", 9)]
        );
    }

    #[test]
    fn days_past_the_limit_are_forgotten() {
        let mut report = ShieldReport::default();
        for n in 0..REPORT_DAYS + 5 {
            report.add(
                &format!("2026-{:02}-{:02}", 1 + n / 28, 1 + n % 28),
                1,
                1,
                [],
            );
        }
        assert_eq!(report.days.len(), REPORT_DAYS);
        assert!(!report.days.contains_key("2026-01-01"));
    }

    #[test]
    fn a_report_survives_its_file_and_an_unreadable_file_is_empty() {
        let folder = tempfile::tempdir().unwrap();
        let path = folder.path().join("Shields/report-1.json");
        assert!(ShieldReport::read(&path).is_empty());
        let mut report = ShieldReport::default();
        report.add("2026-12-05", 9, 3, hosts(&[("ads.example", 3)]));
        report.write(&path).unwrap();
        assert_eq!(ShieldReport::read(&path), report);
        fs::write(&path, b"not json").unwrap();
        assert!(ShieldReport::read(&path).is_empty());
    }
}
