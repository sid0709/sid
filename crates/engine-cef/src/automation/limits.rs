//! The limits a profile puts on its pages (a slower network and processor), as DevTools commands.
//! Each page is sent them when it is made and whenever the choice changes, as it is sent the
//! user agent and time zone its profile presents (`runtime/preferences.rs`).

use browser_core::NetworkConditions;
use serde_json::{Value, json};

pub enum LimitRequest {
    /// Switches the network domain on: the protocol holds the network to a speed only while it
    /// is, and Chromium reports nothing of it that Sid reads.
    EnableNetwork,
    /// Switches the network domain off again, once nothing is held.
    DisableNetwork,
    /// Holds the page's network to a speed, or lets it go as fast as it can (`None`).
    Network(Option<NetworkConditions>),
    /// Makes the page's processor this many times slower; 1 is as fast as it is.
    CpuSlowdown(f64),
}

impl LimitRequest {
    pub(super) fn protocol(self) -> (&'static str, Value) {
        match self {
            Self::EnableNetwork => ("Network.enable", json!({})),
            Self::DisableNetwork => ("Network.disable", json!({})),
            // A throughput of -1 is no limit on that direction, and a latency of 0 no wait.
            Self::Network(None) => (
                "Network.emulateNetworkConditions",
                json!({
                    "offline": false,
                    "latency": 0,
                    "downloadThroughput": -1,
                    "uploadThroughput": -1,
                }),
            ),
            // Never offline: Sid offers no setting that would cut a profile off.
            Self::Network(Some(conditions)) => (
                "Network.emulateNetworkConditions",
                json!({
                    "offline": false,
                    "latency": conditions.latency_ms,
                    "downloadThroughput": conditions.download,
                    "uploadThroughput": conditions.upload,
                }),
            ),
            Self::CpuSlowdown(rate) => (
                "Emulation.setCPUThrottlingRate",
                json!({ "rate": rate.max(1.0) }),
            ),
        }
    }
}

/// The commands that bring a page to `limits`, in the order they are sent. With a network limit:
/// the domain on, then the speed. Without one: the speed back to none, then the domain off, so a
/// page that was held is let go whether or not it ever was.
pub fn commands(limits: &browser_core::ResourceLimits) -> Vec<LimitRequest> {
    let mut commands = Vec::with_capacity(3);
    match limits.network {
        Some(conditions) => {
            commands.push(LimitRequest::EnableNetwork);
            commands.push(LimitRequest::Network(Some(conditions)));
        }
        None => {
            commands.push(LimitRequest::Network(None));
            commands.push(LimitRequest::DisableNetwork);
        }
    }
    commands.push(LimitRequest::CpuSlowdown(limits.cpu_slowdown));
    commands
}

#[cfg(test)]
mod tests {
    use browser_core::{CustomNetwork, NetworkPreset, ResourceLimits};

    use super::*;

    fn methods(limits: &ResourceLimits) -> Vec<&'static str> {
        commands(limits)
            .into_iter()
            .map(|request| request.protocol().0)
            .collect()
    }

    #[test]
    fn a_network_limit_switches_the_domain_on_before_it_sets_the_speed() {
        let limits = ResourceLimits {
            network: NetworkPreset::Slow4G.conditions(CustomNetwork::default()),
            cpu_slowdown: 4.0,
        };
        assert_eq!(
            methods(&limits),
            [
                "Network.enable",
                "Network.emulateNetworkConditions",
                "Emulation.setCPUThrottlingRate"
            ]
        );
        let sent: Vec<_> = commands(&limits)
            .into_iter()
            .map(|request| request.protocol())
            .collect();
        assert_eq!(
            sent[1].1,
            json!({
                "offline": false,
                "latency": 562.5,
                "downloadThroughput": 180_000.0,
                "uploadThroughput": 84_375.0,
            })
        );
        assert_eq!(sent[2].1, json!({ "rate": 4.0 }));
    }

    #[test]
    fn no_limit_lets_every_page_go_and_ends_with_the_domain_off() {
        let sent: Vec<_> = commands(&ResourceLimits::NONE)
            .into_iter()
            .map(|request| request.protocol())
            .collect();
        assert_eq!(sent[0].0, "Network.emulateNetworkConditions");
        assert_eq!(
            sent[0].1,
            json!({
                "offline": false,
                "latency": 0,
                "downloadThroughput": -1,
                "uploadThroughput": -1,
            })
        );
        assert_eq!(sent[1].0, "Network.disable");
        assert_eq!(
            sent[2],
            ("Emulation.setCPUThrottlingRate", json!({ "rate": 1.0 }))
        );
    }

    #[test]
    fn a_page_is_never_sent_offline_or_a_rate_below_one() {
        for preset in NetworkPreset::OPTIONS.map(|(preset, _, _)| preset) {
            let limits = ResourceLimits {
                network: preset.conditions(CustomNetwork::default()),
                cpu_slowdown: 0.0,
            };
            for request in commands(&limits) {
                let (method, params) = request.protocol();
                if method == "Network.emulateNetworkConditions" {
                    assert_eq!(params["offline"], json!(false));
                }
                if method == "Emulation.setCPUThrottlingRate" {
                    assert_eq!(params["rate"], json!(1.0));
                }
            }
        }
    }
}
