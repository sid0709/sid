//! Limits a profile puts on what its pages may use: a slower network and processor, to see how a
//! site does on a poor connection or a weak phone, and how soon tabs left in the background go to
//! sleep. The numbers and their clamping live here, so they can be tested; the engine only sends
//! them to each page. The heap cap of the page scripts is not per profile (every renderer shares
//! the browser's command line), so its flag is made here for the runtime preferences.

use std::time::Duration;

use serde::{Deserialize, Serialize};

/// The slowest a custom network may be, in kilobits a second (1 kB/s).
pub const MIN_KBPS: u32 = 8;
/// The fastest a custom network may be, in kilobits a second (1 Gbit/s).
pub const MAX_KBPS: u32 = 1_000_000;
/// The longest a custom network may make every request wait, in milliseconds.
pub const MAX_LATENCY_MS: u32 = 10_000;
/// The slowest the processor may be made, as a factor.
pub const MAX_CPU_SLOWDOWN: u8 = 20;

/// The processor slowdowns Settings offers, as factors: 1 is no slowdown. Chrome's DevTools
/// offers 4, 6 and 20.
pub const CPU_SLOWDOWNS: [u8; 5] = [1, 2, 4, 6, 20];
/// The times Settings offers for putting a tab to sleep, in minutes: zero is never.
pub const SLEEP_MINUTES: [u16; 5] = [0, 5, 15, 30, 60];
/// The caps on a page's script memory Settings offers, in megabytes: zero is Chromium's own.
pub const JS_HEAP_CHOICES_MB: [u32; 5] = [0, 512, 1024, 2048, 4096];
/// The smallest and largest cap Sid passes on to Chromium. Below the first a page cannot start.
pub const MIN_JS_HEAP_MB: u32 = 128;
pub const MAX_JS_HEAP_MB: u32 = 16_384;

/// A network speed the profile's pages are held to. There is no offline choice: one forgotten
/// would stop the whole profile from loading anything.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum NetworkPreset {
    #[default]
    #[serde(rename = "off")]
    Off,
    #[serde(rename = "3g")]
    ThreeG,
    #[serde(rename = "slow-4g")]
    Slow4G,
    #[serde(rename = "fast-4g")]
    Fast4G,
    #[serde(rename = "custom")]
    Custom,
}

impl NetworkPreset {
    /// Each choice: its value in a form and its name, as Chrome's DevTools names them.
    pub const OPTIONS: [(Self, &'static str, &'static str); 5] = [
        (Self::Off, "off", "Off"),
        (Self::ThreeG, "3g", "3G"),
        (Self::Slow4G, "slow-4g", "Slow 4G"),
        (Self::Fast4G, "fast-4g", "Fast 4G"),
        (Self::Custom, "custom", "Custom"),
    ];

    pub fn from_key(key: &str) -> Option<Self> {
        Self::OPTIONS
            .into_iter()
            .find(|(_, word, _)| *word == key)
            .map(|(preset, _, _)| preset)
    }

    pub fn key(self) -> &'static str {
        Self::OPTIONS
            .into_iter()
            .find(|(preset, _, _)| *preset == self)
            .map_or("off", |(_, word, _)| word)
    }

    /// What the preset holds the network to; `custom` is what the profile set for it.
    pub fn conditions(self, custom: CustomNetwork) -> Option<NetworkConditions> {
        match self {
            Self::Off => None,
            Self::ThreeG => Some(THREE_G),
            Self::Slow4G => Some(SLOW_4G),
            Self::Fast4G => Some(FAST_4G),
            Self::Custom => Some(custom.conditions()),
        }
    }
}

/// What the network is held to, in the units of the DevTools protocol.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct NetworkConditions {
    /// Time each request waits before it starts, in milliseconds.
    pub latency_ms: f64,
    /// Bytes a second the pages may receive.
    pub download: f64,
    /// Bytes a second the pages may send.
    pub upload: f64,
}

// The values of Chrome's DevTools (front_end/core/sdk/NetworkManager.ts), which names the first
// two "3G" (once "Slow 3G") and "Slow 4G" (once "Fast 3G"): a speed in bits a second, most of it
// the page gets, and a latency that is a multiple of the round trip the preset aims at.
const THREE_G: NetworkConditions = NetworkConditions {
    latency_ms: 400.0 * 5.0,
    download: 500.0 * 1000.0 / 8.0 * 0.8,
    upload: 500.0 * 1000.0 / 8.0 * 0.8,
};
const SLOW_4G: NetworkConditions = NetworkConditions {
    latency_ms: 150.0 * 3.75,
    download: 1.6 * 1000.0 * 1000.0 / 8.0 * 0.9,
    upload: 750.0 * 1000.0 / 8.0 * 0.9,
};
const FAST_4G: NetworkConditions = NetworkConditions {
    latency_ms: 60.0 * 2.75,
    download: 9.0 * 1000.0 * 1000.0 / 8.0 * 0.9,
    upload: 1.5 * 1000.0 * 1000.0 / 8.0 * 0.9,
};

/// A network the person described: speeds in kilobits a second, latency in milliseconds.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct CustomNetwork {
    pub download_kbps: u32,
    pub upload_kbps: u32,
    pub latency_ms: u32,
}

impl Default for CustomNetwork {
    /// Where the form starts: a slow mobile connection.
    fn default() -> Self {
        Self {
            download_kbps: 1600,
            upload_kbps: 750,
            latency_ms: 150,
        }
    }
}

impl CustomNetwork {
    /// The network with each number brought into the range that works: a speed of nothing would
    /// mean no limit to the protocol, and a latency of minutes would only look like a hang.
    pub fn clamped(self) -> Self {
        Self {
            download_kbps: self.download_kbps.clamp(MIN_KBPS, MAX_KBPS),
            upload_kbps: self.upload_kbps.clamp(MIN_KBPS, MAX_KBPS),
            latency_ms: self.latency_ms.min(MAX_LATENCY_MS),
        }
    }

    pub fn conditions(self) -> NetworkConditions {
        let this = self.clamped();
        NetworkConditions {
            latency_ms: f64::from(this.latency_ms),
            download: f64::from(this.download_kbps) * 1000.0 / 8.0,
            upload: f64::from(this.upload_kbps) * 1000.0 / 8.0,
        }
    }
}

/// What a profile holds its pages to, as the engine applies it to each page.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ResourceLimits {
    /// The network, or none.
    pub network: Option<NetworkConditions>,
    /// How many times slower than the computer the pages' processor works; 1 is not slower.
    pub cpu_slowdown: f64,
}

impl Default for ResourceLimits {
    fn default() -> Self {
        Self::NONE
    }
}

impl ResourceLimits {
    pub const NONE: Self = Self {
        network: None,
        cpu_slowdown: 1.0,
    };

    /// Whether nothing is limited.
    pub fn is_none(&self) -> bool {
        self.network.is_none() && self.cpu_slowdown <= 1.0
    }
}

/// A processor slowdown brought into the range that works, as the factor sent to a page.
pub fn cpu_slowdown_factor(slowdown: u8) -> f64 {
    f64::from(slowdown.clamp(1, MAX_CPU_SLOWDOWN))
}

/// How long a tab may stay hidden before its page is discarded: the shorter of the two limits
/// that are set, `None` when neither is.
pub fn discard_after(hours: u16, minutes: u16) -> Option<Duration> {
    let hours = (hours > 0).then(|| u64::from(hours) * 60);
    let minutes = (minutes > 0).then(|| u64::from(minutes));
    let shortest = match (hours, minutes) {
        (Some(hours), Some(minutes)) => hours.min(minutes),
        (Some(only), None) | (None, Some(only)) => only,
        (None, None) => return None,
    };
    Some(Duration::from_secs(shortest * 60))
}

/// The `--js-flags` value that caps a renderer's script memory at `limit_mb`, kept beside the
/// flags `existing` already holds; `None` when there is no cap. A cap of an earlier flag of the
/// kind is replaced. Chromium copies the switch to every renderer, so the cap is not per profile
/// and a page that needs more than it gets stops working.
pub fn js_flags(existing: &str, limit_mb: u32) -> Option<String> {
    if limit_mb == 0 {
        return None;
    }
    let cap = limit_mb.clamp(MIN_JS_HEAP_MB, MAX_JS_HEAP_MB);
    let mut flags: Vec<&str> = existing
        .split_whitespace()
        .filter(|flag| {
            !flag.starts_with("--max-old-space-size") && !flag.starts_with("--max_old_space_size")
        })
        .collect();
    let ours = format!("--max-old-space-size={cap}");
    flags.push(&ours);
    Some(flags.join(" "))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_presets_hold_chromes_own_numbers() {
        let custom = CustomNetwork::default();
        assert_eq!(NetworkPreset::Off.conditions(custom), None);
        let three_g = NetworkPreset::ThreeG.conditions(custom).unwrap();
        assert_eq!(three_g.download, 50_000.0);
        assert_eq!(three_g.upload, 50_000.0);
        assert_eq!(three_g.latency_ms, 2000.0);
        let slow = NetworkPreset::Slow4G.conditions(custom).unwrap();
        assert_eq!(slow.download, 180_000.0);
        assert_eq!(slow.upload, 84_375.0);
        assert_eq!(slow.latency_ms, 562.5);
        let fast = NetworkPreset::Fast4G.conditions(custom).unwrap();
        assert_eq!(fast.download, 1_012_500.0);
        assert_eq!(fast.upload, 168_750.0);
        assert_eq!(fast.latency_ms, 165.0);
    }

    #[test]
    fn every_choice_has_a_word_that_names_it_and_none_is_offline() {
        for (preset, word, _) in NetworkPreset::OPTIONS {
            assert_eq!(preset.key(), word);
            assert_eq!(NetworkPreset::from_key(word), Some(preset));
        }
        assert_eq!(NetworkPreset::from_key("offline"), None);
        assert_eq!(NetworkPreset::from_key(""), None);
        // Whatever a profile asks for, a speed is never nothing: that would be no limit.
        for preset in NetworkPreset::OPTIONS.map(|(preset, _, _)| preset) {
            if let Some(conditions) = preset.conditions(CustomNetwork {
                download_kbps: 0,
                upload_kbps: 0,
                latency_ms: 0,
            }) {
                assert!(conditions.download > 0.0 && conditions.upload > 0.0);
            }
        }
    }

    #[test]
    fn a_custom_network_is_brought_into_range_and_turned_into_bytes() {
        let custom = CustomNetwork {
            download_kbps: 800,
            upload_kbps: 400,
            latency_ms: 250,
        };
        assert_eq!(custom.clamped(), custom);
        let conditions = custom.conditions();
        assert_eq!(conditions.download, 100_000.0);
        assert_eq!(conditions.upload, 50_000.0);
        assert_eq!(conditions.latency_ms, 250.0);
        let silly = CustomNetwork {
            download_kbps: 0,
            upload_kbps: u32::MAX,
            latency_ms: u32::MAX,
        }
        .clamped();
        assert_eq!(silly.download_kbps, MIN_KBPS);
        assert_eq!(silly.upload_kbps, MAX_KBPS);
        assert_eq!(silly.latency_ms, MAX_LATENCY_MS);
        // The conditions come out of the clamped numbers too.
        assert_eq!(
            CustomNetwork {
                download_kbps: 0,
                ..custom
            }
            .conditions()
            .download,
            1000.0
        );
    }

    #[test]
    fn nothing_is_limited_until_something_is_set() {
        assert!(ResourceLimits::default().is_none());
        assert!(ResourceLimits::NONE.is_none());
        let slow = ResourceLimits {
            network: NetworkPreset::Fast4G.conditions(CustomNetwork::default()),
            cpu_slowdown: 1.0,
        };
        assert!(!slow.is_none());
        let heavy = ResourceLimits {
            network: None,
            cpu_slowdown: 4.0,
        };
        assert!(!heavy.is_none());
    }

    #[test]
    fn the_processor_is_never_made_faster_or_slower_than_the_protocol_allows() {
        assert_eq!(cpu_slowdown_factor(0), 1.0);
        assert_eq!(cpu_slowdown_factor(1), 1.0);
        assert_eq!(cpu_slowdown_factor(4), 4.0);
        assert_eq!(cpu_slowdown_factor(200), 20.0);
        for slowdown in CPU_SLOWDOWNS {
            assert_eq!(cpu_slowdown_factor(slowdown), f64::from(slowdown));
        }
    }

    #[test]
    fn a_tab_sleeps_at_the_shorter_of_the_two_limits() {
        let minutes = |count: u64| Some(Duration::from_secs(count * 60));
        assert_eq!(discard_after(0, 0), None);
        assert_eq!(discard_after(2, 0), minutes(120));
        assert_eq!(discard_after(0, 15), minutes(15));
        assert_eq!(discard_after(2, 30), minutes(30));
        assert_eq!(discard_after(1, 90), minutes(60));
        assert_eq!(discard_after(6, 60), minutes(60));
    }

    #[test]
    fn the_script_memory_cap_is_a_flag_beside_the_ones_already_there() {
        assert_eq!(js_flags("", 0), None);
        assert_eq!(js_flags("--harmony", 0), None);
        assert_eq!(
            js_flags("", 1024).as_deref(),
            Some("--max-old-space-size=1024")
        );
        assert_eq!(
            js_flags("--harmony", 512).as_deref(),
            Some("--harmony --max-old-space-size=512")
        );
        // A cap that was there is replaced, not doubled.
        assert_eq!(
            js_flags("--max-old-space-size=64 --harmony", 2048).as_deref(),
            Some("--harmony --max-old-space-size=2048")
        );
        assert_eq!(
            js_flags("--max_old_space_size=64", 2048).as_deref(),
            Some("--max-old-space-size=2048")
        );
        // A cap too small for a page to start, or too large to mean anything, is brought in.
        assert_eq!(js_flags("", 1).as_deref(), Some("--max-old-space-size=128"));
        assert_eq!(
            js_flags("", u32::MAX).as_deref(),
            Some("--max-old-space-size=16384")
        );
        for choice in JS_HEAP_CHOICES_MB {
            assert!(choice == 0 || (MIN_JS_HEAP_MB..=MAX_JS_HEAP_MB).contains(&choice));
        }
    }
}
