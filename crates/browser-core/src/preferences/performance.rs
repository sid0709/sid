use std::collections::BTreeSet;

use serde::{Deserialize, Serialize};

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct PerformancePreferences {
    pub pause_after_minutes: u16,
    pub show_inactive_ring: bool,
    pub keep_active: BTreeSet<String>,
}

impl Default for PerformancePreferences {
    fn default() -> Self {
        Self {
            pause_after_minutes: 0,
            show_inactive_ring: true,
            keep_active: BTreeSet::new(),
        }
    }
}
