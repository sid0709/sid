use std::{collections::BTreeSet, time::Duration};

use serde::{Deserialize, Serialize};

use super::limits::{
    CustomNetwork, NetworkPreset, ResourceLimits, cpu_slowdown_factor, discard_after,
};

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
    /// Minutes a tab may stay in the background before its page is discarded, finer than
    /// `discard_after_hours`; the shorter of the two applies. Zero is off.
    pub sleep_after_minutes: u16,
    /// A network speed every page of the profile is held to, to see how a site loads on a poor
    /// connection.
    pub network: NetworkPreset,
    /// What `NetworkPreset::Custom` holds the network to.
    pub custom_network: CustomNetwork,
    /// How many times slower than the computer the pages' processor works: 1 is not slower.
    pub cpu_slowdown: u8,
}

impl Default for PerformancePreferences {
    fn default() -> Self {
        Self {
            pause_after_minutes: 0,
            discard_after_hours: 0,
            archive_after_days: 0,
            show_inactive_ring: true,
            keep_active: BTreeSet::new(),
            sleep_after_minutes: 0,
            network: NetworkPreset::Off,
            custom_network: CustomNetwork::default(),
            cpu_slowdown: 1,
        }
    }
}

impl PerformancePreferences {
    /// What the profile's pages are held to now.
    pub fn limits(&self) -> ResourceLimits {
        ResourceLimits {
            network: self.network.conditions(self.custom_network),
            cpu_slowdown: cpu_slowdown_factor(self.cpu_slowdown),
        }
    }

    /// How long a tab may stay hidden before its page is discarded; none when neither limit is set.
    pub fn discard_after(&self) -> Option<Duration> {
        discard_after(self.discard_after_hours, self.sleep_after_minutes)
    }
}
