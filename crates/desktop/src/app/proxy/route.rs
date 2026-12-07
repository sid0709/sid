//! The way out of the app's own requests about a window's browsing, such as a page sent for
//! translation: the same as its pages take. Through the profile's relay when it has a proxy,
//! and not at all while that relay is not up, so that nothing goes out from this computer.

use std::time::Duration;

use gpui::App;

use super::ProxyStore;
use crate::app::directory;

/// How a request the app makes for a window goes out.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum AppRoute {
    /// No proxy: straight from this computer, as before.
    Direct,
    /// Through the profile's relay on this loopback port, which hands every name to the proxy.
    Relay(u16),
    /// The profile has a proxy whose relay is not up: the request is not made.
    Closed,
}

/// The route of a window's requests. `profile` is the profile its pages belong to, private
/// windows included, as their pages take the same proxy; a guest window has none.
pub(crate) fn route(profile: Option<u64>, private: bool, cx: &App) -> AppRoute {
    let Some(profile) = profile else {
        return AppRoute::Direct;
    };
    if !private && let Some(route) = crate::app::ip_protection::route(profile, cx) {
        return route;
    }
    let proxied = directory(cx)
        .get(profile)
        .is_some_and(|profile| profile.proxy.is_some());
    let relay = cx
        .try_global::<ProxyStore>()
        .and_then(|store| store.relayed.get(&profile).copied());
    decide(proxied, relay)
}

fn decide(proxied: bool, relay: Option<u16>) -> AppRoute {
    match (proxied, relay) {
        (false, _) => AppRoute::Direct,
        (true, Some(port)) => AppRoute::Relay(port),
        (true, None) => AppRoute::Closed,
    }
}

impl AppRoute {
    /// Why a request may not be made on this route, if it may not.
    pub(crate) fn refusal(self) -> Option<&'static str> {
        (self == Self::Closed).then_some(
            "The profile’s proxy is not connected, so nothing was sent from this computer.",
        )
    }

    /// An HTTP agent for this route, or why there is none.
    pub(crate) fn agent(self, limit: Duration) -> Result<ureq::Agent, String> {
        let config = ureq::Agent::config_builder()
            .timeout_global(Some(limit))
            .max_redirects(0);
        let config = match self {
            Self::Direct => config,
            Self::Relay(port) => {
                // `socks5h`: the relay gets the site's name, so this computer never looks it up.
                let proxy = ureq::Proxy::new(&format!("socks5h://127.0.0.1:{port}"))
                    .map_err(|error| error.to_string())?;
                config.proxy(Some(proxy))
            }
            Self::Closed => return Err(self.refusal().unwrap_or_default().into()),
        };
        Ok(config.build().into())
    }
}

#[cfg(test)]
mod tests {
    use std::{
        io::{Read, Write},
        net::TcpListener,
        time::Duration,
    };

    use super::{AppRoute, decide};

    #[test]
    fn a_proxied_profile_never_goes_direct() {
        assert_eq!(decide(false, None), AppRoute::Direct);
        assert_eq!(decide(false, Some(4000)), AppRoute::Direct);
        assert_eq!(decide(true, Some(4000)), AppRoute::Relay(4000));
        assert_eq!(decide(true, None), AppRoute::Closed);
        assert!(AppRoute::Closed.agent(Duration::from_secs(1)).is_err());
    }

    #[test]
    fn a_relay_route_hands_the_name_to_the_relay() {
        let agent = AppRoute::Relay(4000).agent(Duration::from_secs(1)).unwrap();
        let proxy = agent.config().proxy().expect("a proxy");
        assert_eq!(proxy.protocol(), ureq::ProxyProtocol::Socks5h);
        assert_eq!(proxy.host(), "127.0.0.1");
        assert_eq!(proxy.port(), 4000);
        assert!(!proxy.resolve_target());
    }

    /// A request on a relay route reaches the loopback SOCKS5 server, asking for the site by
    /// name: nothing is looked up or sent from here.
    #[test]
    fn a_request_goes_to_the_relay_by_name() {
        let listener = TcpListener::bind(("127.0.0.1", 0)).unwrap();
        let port = listener.local_addr().unwrap().port();
        let relay = std::thread::spawn(move || {
            let (mut client, _) = listener.accept().unwrap();
            let mut greeting = [0; 2];
            client.read_exact(&mut greeting).unwrap();
            let mut methods = vec![0; usize::from(greeting[1])];
            client.read_exact(&mut methods).unwrap();
            client.write_all(&[5, 0]).unwrap();
            let mut request = [0; 5];
            client.read_exact(&mut request).unwrap();
            let mut name = vec![0; usize::from(request[4])];
            client.read_exact(&mut name).unwrap();
            let mut port = [0; 2];
            client.read_exact(&mut port).unwrap();
            // Refused: the test never leaves this computer.
            client.write_all(&[5, 5, 0, 1, 0, 0, 0, 0, 0, 0]).unwrap();
            (
                request[3],
                String::from_utf8(name).unwrap(),
                u16::from_be_bytes(port),
            )
        });
        let agent = AppRoute::Relay(port).agent(Duration::from_secs(5)).unwrap();
        assert!(
            agent
                .get("https://translate.example.invalid/t")
                .call()
                .is_err()
        );
        let (kind, name, port) = relay.join().unwrap();
        assert_eq!(kind, 3, "the address goes as a name");
        assert_eq!(name, "translate.example.invalid");
        assert_eq!(port, 443);
    }
}
