//! The page that warns about a dangerous address, and what its address says.

use super::*;

/// The longest query of the page that warns about an address.
pub(crate) const WARNING_QUERY_LIMIT: usize = 8_192;

/// The address of the page that warns about `address`. It carries the address itself, so that
/// the page can be reloaded and restored with the session, and so that the person can go on to
/// it; an address too long to carry is named by its host alone.
pub fn warning_address(address: &str, threat: Threat) -> String {
    warning_address_from(address, threat, ThreatSource::PublicFeeds)
}

pub fn warning_address_from(address: &str, threat: Threat, source: ThreatSource) -> String {
    let query = |field, value| {
        let mut query = url::form_urlencoded::Serializer::new(String::new());
        query.extend_pairs([("threat", threat.key()), (field, value)]);
        if let ThreatSource::WebRisk { expires_at } = source {
            query.append_pair("web-risk-until", &expires_at.to_string());
        }
        query.finish()
    };
    let mut args = query("address", address);
    if args.len() > WARNING_QUERY_LIMIT {
        let host = canonical_host(address).unwrap_or_default();
        args = query("host", &host);
    }
    format!("sid://warning?{args}")
}

/// What the address of a warning page says.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ThreatWarning {
    pub threat: Threat,
    pub source: ThreatSource,
    /// The address the person was headed to; none when it was too long to carry.
    pub address: Option<String>,
    pub host: String,
}

/// Reads the query of a warning page's address.
pub fn warning_details(query: &str) -> Option<ThreatWarning> {
    let (mut threat, mut address, mut host) = (None, None, None);
    let mut source = ThreatSource::PublicFeeds;
    for (key, value) in url::form_urlencoded::parse(query.as_bytes()) {
        match &*key {
            "threat" => threat = Threat::from_key(&value),
            "address" => address = crate::web_address(&value),
            "host" => host = Some(value.into_owned()),
            "web-risk-until" => {
                source = ThreatSource::WebRisk {
                    expires_at: value.parse().ok()?,
                };
            }
            _ => {}
        }
    }
    let host = address
        .as_deref()
        .and_then(canonical_host)
        .or_else(|| host.filter(|host| valid_host(host)))?;
    Some(ThreatWarning {
        threat: threat?,
        source,
        address,
        host,
    })
}

fn valid_host(host: &str) -> bool {
    !host.is_empty()
        && host.len() <= 253
        && host
            .bytes()
            .all(|byte| byte.is_ascii_alphanumeric() || matches!(byte, b'.' | b'-'))
}
