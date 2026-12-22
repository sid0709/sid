//! What looking for an update found, kept between launches in `updates/last-check.json`, and the
//! limit on looking in the background: one look each time Sid starts, then one answered check every
//! few hours.

use std::{
    fs,
    io::{self, Write as _},
    path::Path,
};

use semver::Version;
use serde::{Deserialize, Serialize};

const FILE: &str = "last-check.json";
/// An answered check holds off the next background check for this long, in seconds. Chrome looks
/// about as often: a release reaches a running Sid the same day it is published.
const INTERVAL: u64 = 5 * 3_600;
/// After a check that got no answer, offline or refused, the next try waits this long, in seconds.
/// The question is a small file, so a short time without a network costs little time.
const RETRY: u64 = 30 * 60;
/// After a release that was found but could not be fetched, the next try waits this long, in
/// seconds: it may download the whole archive again.
const FETCH_RETRY: u64 = 6 * 3_600;

/// The last check, by seconds since 1970. Every field has a default so an older or damaged file
/// reads as a check that never happened.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub(crate) struct Record {
    /// When the release server last answered a check.
    pub(crate) checked: u64,
    /// The newest published version at that answer, when it was newer than the build that asked.
    pub(crate) newer: Option<String>,
    /// The earliest moment to try again after a check that failed; none after one that worked.
    pub(crate) retry_after: u64,
}

impl Record {
    pub(crate) fn load(folder: &Path) -> Self {
        fs::read(folder.join(FILE))
            .ok()
            .and_then(|bytes| serde_json::from_slice(&bytes).ok())
            .unwrap_or_default()
    }

    pub(crate) fn save(&self, folder: &Path) -> io::Result<()> {
        let bytes = serde_json::to_vec(self).map_err(io::Error::other)?;
        fs::create_dir_all(folder)?;
        let mut file = tempfile::NamedTempFile::new_in(folder)?;
        file.write_all(&bytes)?;
        file.persist(folder.join(FILE))?;
        Ok(())
    }

    /// Whether a background check may look at `now`, once Sid has looked since it started: the interval has passed since the last answer, and
    /// a failed try is not too recent. A time in the future means the clock was set back; it
    /// holds nothing off.
    pub(crate) fn due(&self, now: u64) -> bool {
        let answered_long_ago = now.saturating_sub(self.checked) >= INTERVAL
            || self.checked > now.saturating_add(INTERVAL);
        let waiting = self.retry_after > now && self.retry_after <= now.saturating_add(FETCH_RETRY);
        answered_long_ago && !waiting
    }

    /// The release server answered: `newest` is the version it published, if newer than this build.
    pub(crate) fn answered(&mut self, newest: Option<&Version>, now: u64) {
        self.checked = now;
        self.newer = newest.map(Version::to_string);
        self.retry_after = 0;
    }

    /// The check was answered with a release that could not be fetched: it is shown as found, and
    /// the next try waits longer than after a check that got no answer.
    pub(crate) fn fetch_failed(&mut self, newest: Option<&Version>, now: u64) {
        self.newer = newest.map(Version::to_string);
        self.retry_after = now.saturating_add(FETCH_RETRY);
    }

    /// The check got no answer.
    pub(crate) fn failed(&mut self, now: u64) {
        self.retry_after = now.saturating_add(RETRY);
    }
}

/// What Settings > About shows about updates.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub(crate) struct Notice {
    /// A published release newer than this build, found by the last check.
    pub(crate) newer: Option<Version>,
    /// When the last check was answered, in seconds since 1970.
    pub(crate) checked: Option<u64>,
    /// The earlier version an update kept beside this copy, which Go back returns to.
    pub(crate) previous: Option<Version>,
    /// A newer version already fetched and checked, which Sid puts in place when it quits.
    pub(crate) ready: Option<Version>,
}

impl Notice {
    pub(crate) fn new(
        record: &Record,
        current: &Version,
        previous: Option<Version>,
        ready: Option<Version>,
    ) -> Self {
        Self {
            ready: ready.filter(|ready| ready > current),
            newer: record
                .newer
                .as_deref()
                .and_then(|text| Version::parse(text).ok())
                .filter(|newer| newer > current),
            checked: (record.checked > 0).then_some(record.checked),
            previous,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const NOW: u64 = 1_800_000_000;

    fn version(text: &str) -> Version {
        Version::parse(text).unwrap()
    }

    #[test]
    fn a_check_is_due_when_none_was_ever_answered() {
        assert!(Record::default().due(NOW));
    }

    #[test]
    fn at_most_one_answered_check_an_interval() {
        let mut record = Record::default();
        record.answered(None, NOW);
        assert!(!record.due(NOW));
        assert!(!record.due(NOW + INTERVAL - 1));
        assert!(record.due(NOW + INTERVAL));
        assert!(record.due(NOW + 10 * INTERVAL));
    }

    #[test]
    fn a_failed_try_waits_before_the_next_and_does_not_count_as_an_answer() {
        let mut record = Record::default();
        record.answered(Some(&version("0.2.0")), NOW);
        let later = NOW + 3 * INTERVAL;
        assert!(record.due(later));
        record.failed(later);
        assert!(!record.due(later));
        assert!(!record.due(later + RETRY - 1));
        assert!(record.due(later + RETRY));
        assert_eq!(record.checked, NOW, "a failure is not an answer");
        assert_eq!(
            record.newer.as_deref(),
            Some("0.2.0"),
            "and keeps what was found"
        );
        record.answered(None, later + RETRY);
        assert_eq!(record.retry_after, 0);
        assert_eq!(record.newer, None);
    }

    #[test]
    fn a_failed_download_waits_longer_than_a_check_without_an_answer() {
        let mut record = Record::default();
        record.fetch_failed(Some(&version("0.2.0")), NOW);
        assert!(!record.due(NOW + RETRY));
        assert!(!record.due(NOW + FETCH_RETRY - 1));
        assert!(record.due(NOW + FETCH_RETRY));
    }

    #[test]
    fn a_clock_set_back_does_not_hold_checks_off_for_long() {
        let record = Record {
            checked: NOW + 30 * INTERVAL,
            newer: None,
            retry_after: NOW + 30 * INTERVAL,
        };
        assert!(record.due(NOW));
        let recent = Record {
            checked: NOW + 3_600,
            ..Record::default()
        };
        assert!(!recent.due(NOW), "an hour ahead is still today");
    }

    #[test]
    fn what_was_found_is_kept_between_launches() {
        let folder = tempfile::tempdir().unwrap();
        assert_eq!(Record::load(folder.path()), Record::default());
        let mut record = Record::default();
        record.answered(Some(&version("0.3.1")), NOW);
        record.save(folder.path()).unwrap();
        assert_eq!(Record::load(folder.path()), record);
        fs::write(folder.path().join(FILE), b"{ not json").unwrap();
        assert_eq!(Record::load(folder.path()), Record::default());
        fs::write(folder.path().join(FILE), br#"{"checked":5,"future":1}"#).unwrap();
        assert_eq!(Record::load(folder.path()).checked, 5);
    }

    #[test]
    fn only_a_release_newer_than_this_build_is_shown() {
        let mut record = Record::default();
        record.answered(Some(&version("0.2.0")), NOW);
        let shown = Notice::new(&record, &version("0.1.0"), None, None);
        assert_eq!(shown.newer, Some(version("0.2.0")));
        assert_eq!(shown.checked, Some(NOW));
        // The build was updated since: nothing is newer than it.
        assert_eq!(
            Notice::new(&record, &version("0.2.0"), None, None).newer,
            None
        );
        assert_eq!(
            Notice::new(&record, &version("0.3.0"), None, None).newer,
            None
        );
        record.newer = Some("not a version".into());
        assert_eq!(
            Notice::new(&record, &version("0.1.0"), None, None).newer,
            None
        );
        assert_eq!(
            Notice::new(&Record::default(), &version("0.1.0"), None, None).checked,
            None
        );
    }
}
