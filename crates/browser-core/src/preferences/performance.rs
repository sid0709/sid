use std::collections::BTreeSet;

use serde::{Deserialize, Serialize};

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct PerformancePreferences {
    pub pause_after_minutes: u16,
    /// Hours a tab may stay in the background before its page is discarded. Zero is off.
    pub discard_after_hours: u16,
    /// Days a tab may go unviewed before it is closed into the recently closed list. Zero is off.
    pub archive_after_days: u16,
    pub show_inactive_ring: bool,
    pub keep_active: BTreeSet<String>,
}

impl Default for PerformancePreferences {
    fn default() -> Self {
        Self {
            pause_after_minutes: 0,
            discard_after_hours: 0,
            archive_after_days: 0,
            show_inactive_ring: true,
            keep_active: BTreeSet::new(),
        }
    }
}
