/// The HTTPS address a page is asked for at instead, unless it is on this computer.
pub(super) fn upgrade(raw: &str) -> Option<url::Url> {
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
