use std::collections::BTreeSet;

use serde::{Deserialize, Serialize};

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct PerformancePreferences {
    pub pause_after_minutes: u16,
    pub keep_active: BTreeSet<String>,
}
