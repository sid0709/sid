//! An address as the lists see it: its host and path cut out and unescaped.

use super::*;

/// The longest path or query a lookup reads; what follows is ignored, so that a page cannot
/// make the check slow with an address of megabytes.
pub(super) const PART_LIMIT: usize = 4_096;

/// An address as the lists see it: no scheme, port or credentials.
pub(super) struct Parts {
    /// Lower case, with no dots at its ends or twice in a row; an IPv4 address in four numbers.
    pub(super) host: String,
    pub(super) ip: bool,
    /// Beginning with `/`, unescaped and escaped again, with no run of slashes.
    pub(super) path: String,
    pub(super) query: Option<String>,
}

/// The lists' form of a web address, or None for any other.
pub(super) fn parts(address: &str) -> Option<Parts> {
    let cleaned: String = address
        .chars()
        .filter(|c| !matches!(c, '\t' | '\r' | '\n'))
        .collect();
    let url = Url::parse(cleaned.trim()).ok()?;
    if !matches!(url.scheme(), "http" | "https") {
        return None;
    }
    let (host, ip) = match url.host()? {
        Host::Domain(domain) => {
            let labels: Vec<&str> = domain
                .split('.')
                .filter(|label| !label.is_empty())
                .collect();
            if labels.is_empty() {
                return None;
            }
            (labels.join("."), false)
        }
        Host::Ipv4(address) => (address.to_string(), true),
        // The feeds hold no IPv6 hosts.
        Host::Ipv6(_) => return None,
    };
    let path = unescape(url.path(), true);
    let query = url
        .query()
        .filter(|query| !query.is_empty() && query.len() <= PART_LIMIT)
        .map(|query| unescape(query, false));
    Some(Parts {
        host,
        ip,
        path,
        query,
    })
}

/// The host a lookup uses for `address`, lower case and with no dot at its end. None unless
/// `address` is a web address.
pub fn canonical_host(address: &str) -> Option<String> {
    parts(address).map(|parts| parts.host)
}

/// Whether the address is this computer's or its network's, where nothing is looked up: a
/// name with no dot, `localhost` and the names networks keep for themselves, and the loopback,
/// private, link-local and shared addresses.
pub(super) fn is_local(parts: &Parts) -> bool {
    if parts.ip {
        return parts.host.parse::<Ipv4Addr>().is_ok_and(|ip| {
            let [first, second, ..] = ip.octets();
            ip.is_loopback()
                || ip.is_private()
                || ip.is_link_local()
                || ip.is_unspecified()
                || ip.is_broadcast()
                || (first == 100 && (64..128).contains(&second))
        });
    }
    let host = parts.host.as_str();
    !host.contains('.')
        || [".localhost", ".local", ".internal", ".lan", ".home.arpa"]
            .iter()
            .any(|suffix| host.ends_with(suffix))
}

/// Unescapes percent-escapes until none is left, as Safe Browsing does, and escapes what a
/// list could not hold: control characters, space, `#`, `%` and what is not ASCII. Slashes
/// that follow each other are one in a path.
pub(super) fn unescape(text: &str, path: bool) -> String {
    let mut bytes: Vec<u8> = text.bytes().take(PART_LIMIT).collect();
    // Every pass that changes the text shortens it; the passes are counted all the same, for
    // an address made of nothing but escapes of escapes.
    for _ in 0..32 {
        let Some(next) = unescape_once(&bytes) else {
            break;
        };
        bytes = next;
    }
    let mut out = String::with_capacity(bytes.len());
    let mut slash = false;
    for byte in bytes {
        if path && byte == b'/' {
            if slash {
                continue;
            }
            slash = true;
        } else {
            slash = false;
        }
        if !(33..127).contains(&byte) || byte == b'#' || byte == b'%' {
            out.push_str(&format!("%{byte:02X}"));
        } else {
            out.push(char::from(byte));
        }
    }
    out
}

/// `bytes` with each valid `%XX` replaced, or None when there was none.
pub(super) fn unescape_once(bytes: &[u8]) -> Option<Vec<u8>> {
    let digit = |byte: u8| char::from(byte).to_digit(16);
    let mut out = Vec::with_capacity(bytes.len());
    let mut changed = false;
    let mut index = 0;
    while index < bytes.len() {
        if bytes[index] == b'%'
            && let (Some(high), Some(low)) = (
                bytes.get(index + 1).copied().and_then(digit),
                bytes.get(index + 2).copied().and_then(digit),
            )
        {
            out.push((high * 16 + low) as u8);
            changed = true;
            index += 3;
        } else {
            out.push(bytes[index]);
            index += 1;
        }
    }
    changed.then_some(out)
}
