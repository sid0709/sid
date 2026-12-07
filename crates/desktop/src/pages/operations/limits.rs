//! The buttons of Settings > Performance > Resource limits that change the profile's choices.
//! The cap on script memory is not here: it belongs to the whole app, not to a profile, and is an
//! `Operation` of its own.

use browser_core::{CPU_SLOWDOWNS, CustomNetwork, NetworkPreset, SLEEP_MINUTES};

use crate::pages::PageSnapshot;

impl PageSnapshot {
    pub(super) fn change_limits(&mut self, action: &str, field: super::Field<'_>) -> bool {
        let value = field("value");
        let performance = &mut self.preferences.performance;
        match action {
            "network-limit" => {
                let Some(preset) = NetworkPreset::from_key(value) else {
                    return false;
                };
                performance.network = preset;
            }
            "network-custom" => {
                let number = |name: &str| field(name).trim().parse::<u32>().ok();
                let (Some(download_kbps), Some(upload_kbps), Some(latency_ms)) =
                    (number("down"), number("up"), number("latency"))
                else {
                    return false;
                };
                performance.custom_network = CustomNetwork {
                    download_kbps,
                    upload_kbps,
                    latency_ms,
                }
                .clamped();
                performance.network = NetworkPreset::Custom;
            }
            "cpu-limit" => {
                let Some(rate) = value
                    .parse::<u8>()
                    .ok()
                    .filter(|rate| CPU_SLOWDOWNS.contains(rate))
                else {
                    return false;
                };
                performance.cpu_slowdown = rate;
            }
            "sleep-tabs" => {
                let Some(minutes) = value
                    .parse::<u16>()
                    .ok()
                    .filter(|minutes| SLEEP_MINUTES.contains(minutes))
                else {
                    return false;
                };
                performance.sleep_after_minutes = minutes;
            }
            _ => return false,
        }
        true
    }
}

/// The cap on script memory a form asked for, when it is one Settings offers.
pub(super) fn js_heap_limit(value: &str) -> Option<u32> {
    value
        .parse::<u32>()
        .ok()
        .filter(|megabytes| browser_core::JS_HEAP_CHOICES_MB.contains(megabytes))
}

#[cfg(test)]
mod tests {
    use std::collections::HashMap;

    use super::*;

    fn change(snap: &mut PageSnapshot, action: &str, fields: &[(&str, &str)]) -> bool {
        let form: HashMap<&str, &str> = fields.iter().copied().collect();
        let field = |name: &str| form.get(name).copied().unwrap_or("");
        snap.change_limits(action, &field)
    }

    fn snap() -> PageSnapshot {
        super::super::super::snapshot(
            &browser_core::Profile::default(),
            false,
            "",
            "",
            false,
            true,
        )
    }

    #[test]
    fn a_network_speed_is_one_of_the_presets_and_never_offline() {
        let mut snap = snap();
        assert!(change(&mut snap, "network-limit", &[("value", "slow-4g")]));
        assert_eq!(snap.preferences.performance.network, NetworkPreset::Slow4G);
        assert!(change(&mut snap, "network-limit", &[("value", "off")]));
        assert_eq!(snap.preferences.performance.network, NetworkPreset::Off);
        assert!(!change(&mut snap, "network-limit", &[("value", "offline")]));
        assert!(!change(&mut snap, "network-limit", &[]));
        assert_eq!(snap.preferences.performance.network, NetworkPreset::Off);
    }

    #[test]
    fn a_custom_network_is_read_clamped_and_turned_on() {
        let mut snap = snap();
        assert!(change(
            &mut snap,
            "network-custom",
            &[("down", " 800 "), ("up", "400"), ("latency", "250")]
        ));
        let performance = &snap.preferences.performance;
        assert_eq!(performance.network, NetworkPreset::Custom);
        assert_eq!(performance.custom_network.download_kbps, 800);
        assert_eq!(performance.custom_network.upload_kbps, 400);
        assert_eq!(performance.custom_network.latency_ms, 250);
        // Nothing is ever set to a speed of nothing, or to a delay of minutes.
        assert!(change(
            &mut snap,
            "network-custom",
            &[("down", "0"), ("up", "99999999"), ("latency", "999999")]
        ));
        let custom = snap.preferences.performance.custom_network;
        assert_eq!(custom.download_kbps, browser_core::MIN_KBPS);
        assert_eq!(custom.upload_kbps, browser_core::MAX_KBPS);
        assert_eq!(custom.latency_ms, browser_core::MAX_LATENCY_MS);
        // What is not a number changes nothing.
        let before = snap.preferences.performance.clone();
        assert!(!change(
            &mut snap,
            "network-custom",
            &[("down", "fast"), ("up", "1"), ("latency", "1")]
        ));
        assert!(!change(
            &mut snap,
            "network-custom",
            &[("down", "1"), ("up", "-1"), ("latency", "1")]
        ));
        assert_eq!(snap.preferences.performance, before);
    }

    #[test]
    fn the_processor_and_the_sleep_time_take_only_what_settings_offers() {
        let mut snap = snap();
        assert!(change(&mut snap, "cpu-limit", &[("value", "6")]));
        assert_eq!(snap.preferences.performance.cpu_slowdown, 6);
        assert!(change(&mut snap, "cpu-limit", &[("value", "1")]));
        assert_eq!(snap.preferences.performance.cpu_slowdown, 1);
        for bad in ["0", "3", "21", "255", "-4", "fast", ""] {
            assert!(!change(&mut snap, "cpu-limit", &[("value", bad)]), "{bad}");
        }
        assert_eq!(snap.preferences.performance.cpu_slowdown, 1);
        assert!(change(&mut snap, "sleep-tabs", &[("value", "15")]));
        assert_eq!(snap.preferences.performance.sleep_after_minutes, 15);
        assert!(change(&mut snap, "sleep-tabs", &[("value", "0")]));
        assert_eq!(snap.preferences.performance.sleep_after_minutes, 0);
        for bad in ["7", "600", "-1", "soon", ""] {
            assert!(!change(&mut snap, "sleep-tabs", &[("value", bad)]), "{bad}");
        }
        assert!(!change(&mut snap, "something-else", &[("value", "1")]));
    }

    #[test]
    fn the_script_memory_cap_is_one_of_the_choices() {
        assert_eq!(js_heap_limit("0"), Some(0));
        assert_eq!(js_heap_limit("1024"), Some(1024));
        for bad in ["1", "100", "5000", "-512", "lots", ""] {
            assert_eq!(js_heap_limit(bad), None, "{bad}");
        }
    }
}
