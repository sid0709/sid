//! Where each profile's pages go out from: its proxy's relay on this computer's loopback,
//! or Chromium's own settings.

use std::sync::{Arc, Mutex, atomic::AtomicBool};

use cef::*;

use super::preferences::{reset_preference, write_preference};

const PROXY: &str = "proxy";
const WEBRTC: &str = "webrtc.ip_handling_policy";
pub(super) const PREDICTION: &str = "net.network_prediction_options";
/// Chromium preloads nothing: no name is looked up and no connection opened ahead.
pub(super) const NO_PREDICTION: i32 = 2;

/// How a profile's pages reach the network.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum ProxyRoute {
    /// No proxy: Chromium's own settings.
    #[default]
    Direct,
    /// The profile has a proxy whose relay is not up yet: no page of it loads meanwhile.
    Pending,
    /// Through the profile's relay on this loopback port.
    Relay(u16),
    /// Through Sid's authenticated protection relay. Off-the-record contexts ignore this route.
    Protection(u16),
}

impl ProxyRoute {
    pub fn for_private(self, private: bool) -> Self {
        match self {
            Self::Protection(_) if private => Self::Direct,
            _ => self,
        }
    }

    /// The loopback port Chromium is pointed at. A route that is not up yet points at a
    /// port where nothing listens, so that a request fails rather than go out from here.
    fn port(self) -> Option<u16> {
        match self {
            Self::Direct => None,
            Self::Pending => Some(1),
            Self::Relay(port) | Self::Protection(port) => Some(port),
        }
    }
}

/// What a profile's browsing contexts share: its route, whether its tabs block ads, and what the
/// blocker has stopped since the app last asked.
#[derive(Clone)]
pub(crate) struct ProfileNetwork {
    route: Arc<Mutex<ProxyRoute>>,
    pub(crate) web_risk: crate::threats::WebRisk,
    pub(crate) blocks_ads: Arc<AtomicBool>,
    pub(crate) tally: Arc<crate::shields::ShieldTally>,
}

impl Default for ProfileNetwork {
    fn default() -> Self {
        let route = Arc::default();
        Self {
            web_risk: crate::threats::WebRisk::new(Arc::clone(&route)),
            route,
            blocks_ads: Arc::new(AtomicBool::new(true)),
            tally: Arc::default(),
        }
    }
}

impl ProfileNetwork {
    pub(super) fn route(&self) -> ProxyRoute {
        *self.route.lock().unwrap_or_else(|error| error.into_inner())
    }

    /// Returns the route this one replaces.
    pub(super) fn set_route(&self, route: ProxyRoute) -> ProxyRoute {
        std::mem::replace(
            &mut self.route.lock().unwrap_or_else(|error| error.into_inner()),
            route,
        )
    }
}

/// Points a context at its profile's route. A private context is kept in memory over the
/// Default profile's settings, so without a proxy of its own it names the system's rather
/// than inherit that profile's. False when Chromium refused a proxy: nothing may load then.
pub(super) fn apply(context: &RequestContext, route: ProxyRoute, private: bool) -> bool {
    let route = route.for_private(private);
    if let Some(port) = route.port() {
        let server = format!("socks5://127.0.0.1:{port}");
        let proxy = set_proxy(
            context,
            "fixed_servers",
            Some(&server),
            matches!(route, ProxyRoute::Protection(_)),
        );
        // WebRTC would otherwise reach other computers around the proxy.
        let webrtc = set_text(context, WEBRTC, "disable_non_proxied_udp");
        write_preference(context, PREDICTION, &|value| {
            value.set_int(NO_PREDICTION);
        });
        proxy && webrtc
    } else if private {
        set_proxy(context, "system", None, false);
        set_text(context, WEBRTC, "default");
        true
    } else {
        reset_preference(context, PROXY);
        reset_preference(context, WEBRTC);
        true
    }
}

/// Moves a context in use from one route to another, and closes its connections so that
/// nothing goes on the old way. `prediction` is the profile's own preloading choice.
pub(super) fn change(
    context: &RequestContext,
    before: ProxyRoute,
    route: ProxyRoute,
    private: bool,
    prediction: Option<i32>,
) -> bool {
    let before = before.for_private(private);
    let route = route.for_private(private);
    let applied = apply(context, route, private);
    if route == ProxyRoute::Direct
        && let Some(prediction) = prediction
    {
        write_preference(context, PREDICTION, &|value| {
            value.set_int(prediction);
        });
    }
    if before != ProxyRoute::Direct || route != ProxyRoute::Direct {
        let mut done = Closed::new();
        context.close_all_connections(Some(&mut done));
    }
    applied
}

fn set_proxy(
    context: &RequestContext,
    mode: &str,
    server: Option<&str>,
    include_loopback: bool,
) -> bool {
    let Some(proxy) = dictionary_value_create() else {
        return false;
    };
    proxy.set_string(Some(&CefString::from("mode")), Some(&CefString::from(mode)));
    if let Some(server) = server {
        proxy.set_string(
            Some(&CefString::from("server")),
            Some(&CefString::from(server)),
        );
    }
    if include_loopback {
        // Chromium otherwise exempts loopback destinations from explicit proxies.
        proxy.set_string(
            Some(&CefString::from("bypass_list")),
            Some(&CefString::from("<-loopback>")),
        );
    }
    write_preference(context, PROXY, &|value| {
        value.set_dictionary(Some(&mut proxy.clone()));
    })
}

fn set_text(context: &RequestContext, key: &str, text: &str) -> bool {
    write_preference(context, key, &|value| {
        value.set_string(Some(&CefString::from(text)));
    })
}

// CEF's wrapper takes a callback: closing the connections is not waited for.
wrap_completion_callback! {
    struct Closed {}
    impl CompletionCallback {
        fn on_complete(&self) {}
    }
}

#[cfg(test)]
mod tests {
    use super::ProxyRoute;

    #[test]
    fn the_account_relay_never_runs_in_private_contexts() {
        assert_eq!(
            ProxyRoute::Protection(1234).for_private(false),
            ProxyRoute::Protection(1234)
        );
        assert_eq!(
            ProxyRoute::Protection(1234).for_private(true),
            ProxyRoute::Direct
        );
        assert_eq!(
            ProxyRoute::Relay(1234).for_private(true),
            ProxyRoute::Relay(1234)
        );
    }
}
