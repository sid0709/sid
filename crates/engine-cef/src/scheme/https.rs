//! Asking pages for HTTPS first: the upgrade of a page's address, the sites the person let
//! load over HTTP after HTTPS failed, and the HTTP address offered when it does.

use std::{
    collections::HashSet,
    sync::{
        Mutex,
        atomic::{AtomicBool, Ordering},
    },
};

/// Whether a window's pages are asked for over HTTPS, and the sites the person chose to load
/// over HTTP anyway (by host, until Sid quits). It carries too whether the window's pages are
/// looked at for dangerous sites, which the same preferences set.
#[derive(Default)]
pub(crate) struct HttpsPolicy {
    pub(crate) only: AtomicBool,
    pub(crate) warns: crate::threats::Warns,
    pub(crate) web_risk: Option<crate::threats::WebRisk>,
    allowed: Mutex<HashSet<String>>,
}

impl HttpsPolicy {
    pub(crate) fn new(web_risk: Option<crate::threats::WebRisk>) -> Self {
        Self {
            web_risk,
            ..Self::default()
        }
    }

    /// The HTTPS address to ask for in place of `raw`, when HTTPS is asked for and the site
    /// was not let through over HTTP.
    pub(crate) fn upgrade(&self, raw: &str) -> Option<url::Url> {
        if !self.only.load(Ordering::Relaxed) {
            return None;
        }
        let address = upgrade(raw)?;
        let host = address.host_str()?.to_ascii_lowercase();
        let allowed = self.allowed.lock().ok()?.contains(&host);
        (!allowed).then_some(address)
    }

    /// Lets a site load over HTTP until Sid quits.
    pub(crate) fn allow_http(&self, host: &str) {
        if let Ok(mut allowed) = self.allowed.lock() {
            allowed.insert(host.to_ascii_lowercase());
        }
    }
}

/// The HTTP address to offer when the load of `failed` did not work and it was the HTTPS
/// address Sid asked for in place of `upgraded`'s HTTP one. A page the person asked for over
/// HTTPS has no HTTP address to fall back on.
pub(crate) fn fallback(upgraded: &Mutex<Option<String>>, failed: &str) -> Option<String> {
    let mut upgraded = upgraded.lock().ok()?;
    if upgraded.as_deref() != Some(failed) {
        return None;
    }
    upgraded.take();
    let mut address = url::Url::parse(failed).ok()?;
    address.set_scheme("http").ok()?;
    Some(address.to_string())
}

/// The HTTPS address a page is asked for at instead, unless it is on this computer.
fn upgrade(raw: &str) -> Option<url::Url> {
    let mut target = url::Url::parse(raw).ok()?;
    if target.scheme() != "http" {
        return None;
    }
    let local = match target.host()? {
        url::Host::Domain(host) => host.eq_ignore_ascii_case("localhost"),
        url::Host::Ipv4(host) => host.is_loopback(),
        url::Host::Ipv6(host) => host.is_loopback(),
    };
    if local {
        return None;
    }
    target.set_scheme("https").ok()?;
    Some(target)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_asked_for_pages_are_upgraded() {
        let policy = HttpsPolicy::default();
        assert_eq!(policy.upgrade("http://example.com/a"), None);
        policy.only.store(true, Ordering::Relaxed);
        assert_eq!(
            policy.upgrade("http://example.com/a").map(String::from),
            Some("https://example.com/a".into())
        );
        assert_eq!(policy.upgrade("http://localhost:8080/"), None);
        assert_eq!(policy.upgrade("https://example.com/"), None);
    }

    #[test]
    fn a_site_let_through_stays_on_http() {
        let policy = HttpsPolicy::default();
        policy.only.store(true, Ordering::Relaxed);
        policy.allow_http("Example.com");
        assert_eq!(policy.upgrade("http://example.com/a"), None);
        assert!(policy.upgrade("http://other.example/").is_some());
    }

    #[test]
    fn only_the_upgraded_address_falls_back() {
        let upgraded = Mutex::new(Some("https://example.com/a?b=1".to_owned()));
        assert_eq!(fallback(&upgraded, "https://other.example/"), None);
        assert_eq!(
            fallback(&upgraded, "https://example.com/a?b=1").as_deref(),
            Some("http://example.com/a?b=1")
        );
        // Offered once.
        assert_eq!(fallback(&upgraded, "https://example.com/a?b=1"), None);
    }
}
