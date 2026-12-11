//! The check that Tor windows really go out through Tor. Once Tor says it can carry traffic, Sid
//! asks the Tor Project's own check service, through Tor's SOCKS listener as the windows use it,
//! whether the request came from the Tor network, and from which address. The service sees what
//! every site a Tor window opens would see: a Tor exit's address, never this computer's.

use std::{sync::mpsc, thread, time::Duration};

use serde_json::Value;

use crate::locale::phrase;

/// The Tor Project's service that says whether a request came through Tor.
pub(crate) const CHECK_URL: &str = "https://check.torproject.org/api/ip";
/// The page of the same service, for a person to open in a Tor window.
pub(crate) const CHECK_PAGE: &str = "https://check.torproject.org/";

/// Where the check stands, as the pages and the bar show it.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub(crate) enum Check {
    /// Not asked: Tor is not ready.
    #[default]
    Idle,
    Checking,
    /// The service saw the request come from the Tor network, at this exit address.
    Through(String),
    /// The service saw a request that did not come through Tor: something is wrong.
    NotThrough(String),
    /// The service could not be asked. Why, in words.
    Failed(String),
}

/// Asks the service on a thread of its own, through Tor's SOCKS listener on `socks_port`.
pub(super) fn start(socks_port: u16) -> mpsc::Receiver<Check> {
    let (send, receive) = mpsc::channel();
    let _ = thread::Builder::new()
        .name("sid-tor-check".into())
        .spawn(move || {
            let _ = send.send(match ask(socks_port) {
                Ok((true, address)) => Check::Through(address),
                Ok((false, address)) => Check::NotThrough(address),
                Err(why) => Check::Failed(why),
            });
        });
    receive
}

fn ask(socks_port: u16) -> Result<(bool, String), String> {
    // `socks5h`: Tor looks up the name, as for the windows' pages; it refuses an address looked up
    // here (`SafeSocks`).
    let proxy = ureq::Proxy::new(&format!("socks5h://127.0.0.1:{socks_port}"))
        .map_err(|error| error.to_string())?;
    let agent: ureq::Agent = ureq::Agent::config_builder()
        .proxy(Some(proxy))
        .timeout_global(Some(Duration::from_secs(60)))
        .build()
        .into();
    let mut response = agent
        .get(CHECK_URL)
        .call()
        .map_err(|error| phrase("{} could not be fetched: {}", &[&CHECK_URL, &error]))?;
    let body = response
        .body_mut()
        .with_config()
        .limit(64 * 1024)
        .read_to_string()
        .map_err(|error| phrase("{} could not be read: {}", &[&CHECK_URL, &error]))?;
    read(&body)
}

/// The service's answer: `{"IsTor": true, "IP": "185.220.101.4"}`.
fn read(body: &str) -> Result<(bool, String), String> {
    let answer: Value = serde_json::from_str(body).map_err(|error| error.to_string())?;
    let through = answer["IsTor"]
        .as_bool()
        .ok_or_else(|| "the check service gave no answer".to_owned())?;
    // Only an address is shown of what the service said.
    let address = answer["IP"]
        .as_str()
        .and_then(|text| text.parse::<std::net::IpAddr>().ok())
        .map(|address| address.to_string())
        .unwrap_or_default();
    Ok((through, address))
}

#[cfg(test)]
mod tests {
    use super::read;

    #[test]
    fn the_answer_says_whether_the_request_came_through_tor_and_from_where() {
        assert_eq!(
            read(r#"{"IsTor":true,"IP":"185.220.101.4"}"#),
            Ok((true, "185.220.101.4".to_owned()))
        );
        assert_eq!(
            read(r#"{"IsTor":false,"IP":"203.0.113.9"}"#),
            Ok((false, "203.0.113.9".to_owned()))
        );
        assert_eq!(
            read(r#"{"IsTor":true,"IP":"2001:db8::1"}"#),
            Ok((true, "2001:db8::1".to_owned()))
        );
        // Anything that is not an address is not shown.
        assert_eq!(
            read(r#"{"IsTor":true,"IP":"<b>here</b>"}"#),
            Ok((true, String::new()))
        );
        assert!(read("not json").is_err());
        assert!(read(r#"{"IP":"1.2.3.4"}"#).is_err());
    }
}
